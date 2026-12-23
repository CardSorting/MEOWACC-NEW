// [LAYER: INFRASTRUCTURE]
// Private internal Worker-to-Container Cloudflare R2 bridge (`/api/_internal/r2/*`).
// Exposes the Worker's native `env.ARTIFACTS` (`meowacc-r2`) binding so `MeowaccContainer`
// persists and hydrates sealed GLXB telemetry shards across ephemeral container restarts.
// Strictly isolated from browsers/CORS and gated by constant-time `MEOWACC_INTERNAL_SECRET`.

export interface InternalR2ObjectBody {
  readonly key?: string;
  readonly size?: number;
  arrayBuffer(): Promise<ArrayBuffer>;
}

export interface InternalR2BucketLike {
  get(key: string): Promise<InternalR2ObjectBody | unknown | null>;
  put?(
    key: string,
    value: ArrayBuffer | Uint8Array | string,
    options?: { httpMetadata?: { contentType?: string } }
  ): Promise<unknown>;
  delete?(key: string): Promise<void>;
  list?(options?: {
    prefix?: string;
    limit?: number;
  }): Promise<{ objects?: Array<{ key: string; size?: number }> }>;
}

export interface InternalR2BridgeEnv {
  ARTIFACTS?: InternalR2BucketLike;
  MEOWACC_INTERNAL_SECRET?: string;
}

export const INTERNAL_R2_BRIDGE_PREFIX = "/api/_internal/r2";
const OBJECT_PREFIX = `${INTERNAL_R2_BRIDGE_PREFIX}/object/`;
const LIST_PATH = `${INTERNAL_R2_BRIDGE_PREFIX}/list`;
const MIN_SECRET_LEN = 16;
const MAX_OBJECT_BYTES = 16 * 1024 * 1024;

const PRIVATE_R2_HEADERS: Record<string, string> = {
  "cache-control": "no-store, private",
  "x-robots-tag": "noindex, nofollow",
  "x-meowacc-scope": "internal-r2-bridge",
};

function r2Json(payload: unknown, status: number): Response {
  return Response.json(payload, {
    status,
    headers: { ...PRIVATE_R2_HEADERS },
  });
}

async function sha256Bytes(data: Uint8Array): Promise<Uint8Array> {
  const copy = new Uint8Array(data.byteLength);
  copy.set(data);
  const digest = await crypto.subtle.digest("SHA-256", copy);
  return new Uint8Array(digest);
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
    lower.includes("changeme") ||
    lower.includes("replace") ||
    lower.includes("placeholder") ||
    lower.includes("example")
  );
}

function extractBearerToken(request: Request): string | null {
  const auth = request.headers.get("authorization");
  if (!auth) return null;
  const trimmed = auth.trim();
  if (!trimmed.toLowerCase().startsWith("bearer ")) return null;
  const token = trimmed.slice(7).trim();
  return token.length > 0 ? token : null;
}

function decodeAndValidateKey(rawSuffix: string): string | null {
  let decoded: string;
  try {
    decoded = decodeURIComponent(rawSuffix);
  } catch {
    return null;
  }
  if (!decoded || decoded.length > 512 || decoded.startsWith("/")) {
    return null;
  }
  for (let i = 0; i < decoded.length; i += 1) {
    if (decoded.charCodeAt(i) < 0x20) return null;
  }
  const segments = decoded.split("/");
  if (segments.some((s) => s === "" || s === "." || s === "..")) {
    return null;
  }
  return decoded;
}

export async function handleInternalR2BridgeRequest(
  request: Request,
  url: URL,
  env: InternalR2BridgeEnv
): Promise<Response> {
  if (request.headers.get("origin")) {
    return r2Json({ error: "browser_origin_forbidden" }, 403);
  }

  const expectedSecret = env.MEOWACC_INTERNAL_SECRET?.trim() ?? "";
  if (expectedSecret.length < MIN_SECRET_LEN || isPlaceholderSecret(expectedSecret)) {
    return r2Json({ error: "internal_secret_not_configured" }, 503);
  }

  const provided = extractBearerToken(request);
  if (!provided || !(await constantTimeEqualSecret(provided, expectedSecret))) {
    return r2Json({ error: "unauthorized" }, 401);
  }

  if (!env.ARTIFACTS) {
    return r2Json({ error: "r2_binding_unavailable" }, 503);
  }

  if (url.pathname === LIST_PATH && request.method === "GET") {
    if (typeof env.ARTIFACTS.list !== "function") {
      return r2Json({ error: "r2_list_unavailable" }, 501);
    }
    const prefix = url.searchParams.get("prefix") ?? "";
    const rawLimit = Number(url.searchParams.get("limit") ?? "1000");
    const limit = Number.isFinite(rawLimit) ? Math.min(Math.max(1, rawLimit), 1000) : 1000;
    try {
      const listed = await env.ARTIFACTS.list({ prefix, limit });
      const keys = (listed?.objects ?? []).map((o) => ({
        key: o.key,
        size: o.size ?? 0,
      }));
      return r2Json({ keys }, 200);
    } catch (err) {
      console.error("[meowacc:r2-bridge] list failed:", err);
      return r2Json({ error: "r2_list_failed" }, 500);
    }
  }

  if (!url.pathname.startsWith(OBJECT_PREFIX)) {
    return r2Json({ error: "not_found" }, 404);
  }

  const key = decodeAndValidateKey(url.pathname.slice(OBJECT_PREFIX.length));
  if (!key) {
    return r2Json({ error: "invalid_r2_key" }, 400);
  }

  if (request.method === "GET") {
    try {
      const obj = (await env.ARTIFACTS.get(key)) as InternalR2ObjectBody | null;
      if (!obj || typeof obj.arrayBuffer !== "function") {
        return r2Json({ error: "not_found", key }, 404);
      }
      const bytes = await obj.arrayBuffer();
      return new Response(bytes, {
        status: 200,
        headers: {
          ...PRIVATE_R2_HEADERS,
          "content-type": "application/octet-stream",
        },
      });
    } catch (err) {
      console.error("[meowacc:r2-bridge] get failed:", key, err);
      return r2Json({ error: "r2_get_failed" }, 500);
    }
  }

  if (request.method === "PUT") {
    if (typeof env.ARTIFACTS.put !== "function") {
      return r2Json({ error: "r2_put_unavailable" }, 501);
    }
    const contentLength = Number(request.headers.get("content-length") ?? "0");
    if (Number.isFinite(contentLength) && contentLength > MAX_OBJECT_BYTES) {
      return r2Json({ error: "payload_too_large" }, 413);
    }
    const body = await request.arrayBuffer();
    if (body.byteLength > MAX_OBJECT_BYTES) {
      return r2Json({ error: "payload_too_large" }, 413);
    }
    try {
      await env.ARTIFACTS.put(key, body, {
        httpMetadata: { contentType: "application/octet-stream" },
      });
      return r2Json({ ok: true, key, size: body.byteLength }, 200);
    } catch (err) {
      console.error("[meowacc:r2-bridge] put failed:", key, err);
      return r2Json({ error: "r2_put_failed" }, 500);
    }
  }

  if (request.method === "DELETE") {
    if (typeof env.ARTIFACTS.delete !== "function") {
      return r2Json({ error: "r2_delete_unavailable" }, 501);
    }
    try {
      await env.ARTIFACTS.delete(key);
      return r2Json({ ok: true, key }, 200);
    } catch (err) {
      console.error("[meowacc:r2-bridge] delete failed:", key, err);
      return r2Json({ error: "r2_delete_failed" }, 500);
    }
  }

  return r2Json({ error: "method_not_allowed" }, 405);
}
