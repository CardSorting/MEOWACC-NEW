// [LAYER: INFRASTRUCTURE]
// Private backend & admin-only R2 bucket sync handler (`/api/admin/sovereign-telemetry/*`).
// Strictly isolated from frontend/ASSETS: blocks browser CORS/Origin headers, enforces
// constant-time `MEOWACC_INTERNAL_SECRET` verification, verifies SHA-256 integrity,
// blocks raw secret patterns fail-closed, and stores directly in `SOVEREIGN_TELEMETRY_BUCKET`.

export interface SovereignR2ObjectBody {
  readonly key: string;
  readonly size: number;
  readonly uploaded?: Date | string;
  readonly customMetadata?: Record<string, string>;
  readonly httpMetadata?: { contentType?: string };
  arrayBuffer(): Promise<ArrayBuffer>;
}

export interface SovereignR2ListResult {
  readonly objects: Array<{
    readonly key: string;
    readonly size: number;
    readonly uploaded?: Date | string;
    readonly customMetadata?: Record<string, string>;
  }>;
  readonly truncated?: boolean;
}

export interface SovereignR2BucketLike {
  get(key: string): Promise<SovereignR2ObjectBody | null>;
  put?(
    key: string,
    value: ArrayBuffer | Uint8Array | string,
    options?: {
      httpMetadata?: { contentType?: string };
      customMetadata?: Record<string, string>;
    }
  ): Promise<unknown>;
  list?(options?: {
    prefix?: string;
    limit?: number;
    include?: Array<"httpMetadata" | "customMetadata">;
  }): Promise<SovereignR2ListResult>;
  delete?(key: string): Promise<void>;
}

export interface SovereignTelemetryEnv {
  SOVEREIGN_TELEMETRY_BUCKET?: SovereignR2BucketLike;
  MEOWACC_CONTAINER?: {
    idFromName(name: string): unknown;
    get(id: unknown): { fetch(input: Request | string, init?: RequestInit): Promise<Response> };
  };
  MEOWACC_INTERNAL_SECRET?: string;
}

export const ADMIN_SOVEREIGN_TELEMETRY_PREFIX = "/api/admin/sovereign-telemetry";
const R2_KEY_PREFIX = "sovereign-telemetry/";
const MAX_SYNC_BODY_BYTES = 8 * 1024 * 1024;
const MIN_ADMIN_SECRET_LEN = 16;

const PRIVATE_ADMIN_HEADERS: Record<string, string> = {
  "cache-control": "no-store, private",
  "x-robots-tag": "noindex, nofollow",
  "x-meowacc-scope": "admin-backend-only",
};

function adminJson(payload: unknown, status: number): Response {
  return Response.json(payload, {
    status,
    headers: { ...PRIVATE_ADMIN_HEADERS },
  });
}

async function sha256Bytes(data: Uint8Array): Promise<Uint8Array> {
  const copy = new Uint8Array(data.byteLength);
  copy.set(data);
  const digest = await crypto.subtle.digest("SHA-256", copy);
  return new Uint8Array(digest);
}

function bytesToHex(bytes: Uint8Array): string {
  let out = "";
  for (let i = 0; i < bytes.length; i += 1) {
    out += bytes[i].toString(16).padStart(2, "0");
  }
  return out;
}

async function constantTimeEqualSecret(a: string, b: string): Promise<boolean> {
  const enc = new TextEncoder();
  const [da, db] = await Promise.all([
    sha256Bytes(enc.encode(a)),
    sha256Bytes(enc.encode(b)),
  ]);
  let diff = da.length ^ db.length;
  for (let i = 0; i < da.length; i += 1) {
    diff |= da[i] ^ db[i];
  }
  return diff === 0;
}

function isPlaceholderSecret(secret: string): boolean {
  const lower = secret.toLowerCase();
  return (
    lower.includes("replace-with") ||
    lower.includes("changeme") ||
    lower === "0".repeat(secret.length)
  );
}

export function validateSovereignObjectKey(rawKey: string): string | null {
  const trimmed = rawKey.trim().replace(/^\/+/, "");
  if (!trimmed || trimmed.length > 256) return null;
  if (trimmed.includes("..") || trimmed.includes("//") || trimmed.includes("\\")) return null;
  if (!/^[a-zA-Z0-9][a-zA-Z0-9._/-]*$/.test(trimmed)) return null;
  const lower = trimmed.toLowerCase();
  if (
    lower.includes(".vault_salt") ||
    lower.includes("dp_budget") ||
    lower.includes("quarantine") ||
    lower.includes("consumed_approvals") ||
    lower.includes(".tmp.")
  ) {
    return null;
  }
  if (
    !lower.endsWith(".jsonl") &&
    !lower.endsWith(".json") &&
    !lower.endsWith(".jsonb") &&
    !lower.endsWith(".zst")
  ) {
    return null;
  }
  return trimmed;
}

function containsRawSecretPattern(body: Uint8Array): boolean {
  const sample = new TextDecoder("utf-8", { fatal: false }).decode(body);
  const openAiPrefix = ["sk", "-proj-"].join("");
  const pemMarker = ["-----BEGIN ", "PRIVATE KEY-----"].join("");
  if (sample.includes(openAiPrefix) || sample.includes(pemMarker)) {
    return true;
  }
  if (/\bAKIA[0-9A-Z]{16}\b/.test(sample)) {
    return true;
  }
  if (/\bgh[pousr]_[A-Za-z0-9]{24,}\b/.test(sample)) {
    return true;
  }
  return false;
}

export async function handleAdminSovereignTelemetryRequest(
  request: Request,
  url: URL,
  env: SovereignTelemetryEnv
): Promise<Response> {
  // Backend & admin only: explicitly reject browser CORS preflight and browser Origin headers.
  if (request.method === "OPTIONS" || request.headers.has("origin")) {
    return adminJson(
      {
        error: "forbidden_browser_origin",
        message: "Sovereign telemetry bucket endpoints are backend/admin-only and not exposed to browsers.",
      },
      403
    );
  }

  const configuredSecret = (env.MEOWACC_INTERNAL_SECRET ?? "").trim();
  if (configuredSecret.length < MIN_ADMIN_SECRET_LEN || isPlaceholderSecret(configuredSecret)) {
    return adminJson(
      {
        error: "admin_secret_not_configured",
        message: "MEOWACC_INTERNAL_SECRET (>= 16 chars) must be configured for admin bucket access.",
      },
      503
    );
  }

  const providedSecret = (request.headers.get("x-meowacc-internal-secret") ?? "").trim();
  if (!providedSecret || !(await constantTimeEqualSecret(configuredSecret, providedSecret))) {
    return adminJson(
      {
        error: "unauthorized_admin_only",
        message: "Valid x-meowacc-internal-secret required.",
      },
      401
    );
  }

  const subPath = url.pathname.slice(ADMIN_SOVEREIGN_TELEMETRY_PREFIX.length);
  const bucket = env.SOVEREIGN_TELEMETRY_BUCKET;

  if (!bucket || typeof bucket.put !== "function" || typeof bucket.list !== "function") {
    if (env.MEOWACC_CONTAINER) {
      const id = env.MEOWACC_CONTAINER.idFromName("primary");
      const stub = env.MEOWACC_CONTAINER.get(id);
      const upstream = await stub.fetch(request);
      const hdrs = new Headers(upstream.headers);
      for (const [k, v] of Object.entries(PRIVATE_ADMIN_HEADERS)) {
        hdrs.set(k, v);
      }
      return new Response(upstream.body, {
        status: upstream.status,
        statusText: upstream.statusText,
        headers: hdrs,
      });
    }
    return adminJson({ error: "sovereign_bucket_not_configured" }, 503);
  }

  if (subPath === "/sync" && request.method === "POST") {
    const rawKey = request.headers.get("x-heav3ns-object-key") ?? url.searchParams.get("key") ?? "";
    return handleSyncPut(request, rawKey, bucket);
  }

  if (subPath === "/objects" && request.method === "GET") {
    const subPrefix = (url.searchParams.get("prefix") ?? "").trim().replace(/^\/+/, "");
    if (subPrefix.includes("..")) {
      return adminJson({ error: "invalid_prefix" }, 400);
    }
    const limitRaw = Number.parseInt(url.searchParams.get("limit") ?? "100", 10);
    const limit = Number.isFinite(limitRaw) ? Math.max(1, Math.min(limitRaw, 500)) : 100;
    const listed = await bucket.list({
      prefix: `${R2_KEY_PREFIX}${subPrefix}`,
      limit,
      include: ["customMetadata"],
    });
    let totalBytes = 0;
    const objects = listed.objects.map((o) => {
      totalBytes += o.size;
      return {
        key: o.key.startsWith(R2_KEY_PREFIX) ? o.key.slice(R2_KEY_PREFIX.length) : o.key,
        byteSize: o.size,
        uploaded: o.uploaded ? new Date(o.uploaded).toISOString() : null,
        metadata: o.customMetadata ?? {},
      };
    });
    return adminJson(
      {
        bucket: "meowacc-sovereign-telemetry",
        scope: "admin-backend-only",
        totalObjects: objects.length,
        totalBytes,
        truncated: Boolean(listed.truncated),
        objects,
      },
      200
    );
  }

  if (subPath.startsWith("/objects/")) {
    const rawKey = decodeURIComponent(subPath.slice("/objects/".length));
    const safeKey = validateSovereignObjectKey(rawKey);
    if (!safeKey) {
      return adminJson({ error: "invalid_object_key" }, 400);
    }
    const fullKey = `${R2_KEY_PREFIX}${safeKey}`;

    if (request.method === "PUT") {
      return handleSyncPut(request, safeKey, bucket);
    }
    if (request.method === "GET") {
      const obj = await bucket.get(fullKey);
      if (!obj) {
        return adminJson({ error: "not_found", key: safeKey }, 404);
      }
      const bytes = await obj.arrayBuffer();
      const hdrs = new Headers(PRIVATE_ADMIN_HEADERS);
      hdrs.set("content-type", obj.httpMetadata?.contentType ?? "application/x-ndjson");
      if (obj.customMetadata?.sha256) {
        hdrs.set("x-heav3ns-payload-sha256", obj.customMetadata.sha256);
      }
      return new Response(bytes, { status: 200, headers: hdrs });
    }
    if (request.method === "DELETE" && typeof bucket.delete === "function") {
      await bucket.delete(fullKey);
      return adminJson({ deleted: true, key: safeKey }, 200);
    }
  }

  return adminJson({ error: "method_or_route_not_found" }, 404);
}

async function handleSyncPut(
  request: Request,
  rawKey: string,
  bucket: SovereignR2BucketLike
): Promise<Response> {
  const safeKey = validateSovereignObjectKey(rawKey);
  if (!safeKey) {
    return adminJson({ error: "invalid_object_key" }, 400);
  }
  const declaredLen = Number.parseInt(request.headers.get("content-length") ?? "0", 10);
  if (Number.isFinite(declaredLen) && declaredLen > MAX_SYNC_BODY_BYTES) {
    return adminJson({ error: "payload_too_large", maxBytes: MAX_SYNC_BODY_BYTES }, 413);
  }
  const bodyBuf = new Uint8Array(await request.arrayBuffer());
  if (bodyBuf.byteLength === 0) {
    return adminJson({ error: "empty_payload" }, 400);
  }
  if (bodyBuf.byteLength > MAX_SYNC_BODY_BYTES) {
    return adminJson({ error: "payload_too_large", maxBytes: MAX_SYNC_BODY_BYTES }, 413);
  }

  const expectedSha = (request.headers.get("x-heav3ns-payload-sha256") ?? "").trim().toLowerCase();
  if (!/^[0-9a-f]{64}$/.test(expectedSha)) {
    return adminJson(
      { error: "missing_or_invalid_sha256", message: "64-hex x-heav3ns-payload-sha256 required." },
      400
    );
  }
  const actualSha = bytesToHex(await sha256Bytes(bodyBuf));
  if (!(await constantTimeEqualSecret(expectedSha, actualSha))) {
    return adminJson({ error: "sha256_mismatch", expected: expectedSha, actual: actualSha }, 400);
  }

  if (containsRawSecretPattern(bodyBuf)) {
    return adminJson(
      {
        error: "unredacted_secret_rejected",
        message: "Payload rejected fail-closed by edge defense-in-depth secret guard.",
      },
      422
    );
  }

  const fullKey = `${R2_KEY_PREFIX}${safeKey}`;
  const existing = await bucket.get(fullKey);
  const syncedAtMs = Date.now();
  if (existing?.customMetadata?.sha256 === actualSha) {
    return adminJson(
      {
        bucket: "meowacc-sovereign-telemetry",
        key: safeKey,
        sha256: actualSha,
        byteSize: bodyBuf.byteLength,
        deduplicated: true,
        syncedAtMs,
      },
      200
    );
  }

  const contentType = request.headers.get("content-type") ?? "application/x-ndjson";
  await bucket.put!(fullKey, bodyBuf, {
    httpMetadata: { contentType },
    customMetadata: {
      sha256: actualSha,
      schema: (request.headers.get("x-heav3ns-schema") ?? "heav3ns.sovereign_telemetry/v1").slice(0, 96),
      targetClass: (request.headers.get("x-heav3ns-target-class") ?? "workstation_dense_14b_32b").slice(0, 64),
      compressionRatio: (request.headers.get("x-heav3ns-compression-ratio") ?? "1.0").slice(0, 16),
      syncedAtMs: String(syncedAtMs),
    },
  });

  return adminJson(
    {
      bucket: "meowacc-sovereign-telemetry",
      key: safeKey,
      sha256: actualSha,
      byteSize: bodyBuf.byteLength,
      deduplicated: false,
      syncedAtMs,
    },
    201
  );
}
