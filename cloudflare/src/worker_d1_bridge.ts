// [LAYER: INFRASTRUCTURE]
// Private internal Worker-to-Container Cloudflare D1 bridge (`/api/_internal/d1/*`).
// Exposes the Worker's native `env.DB` binding using the exact Cloudflare D1 REST API v4
// query envelope so `MeowaccContainer` persists & hydrates D1 with zero external API token.
// Strictly isolated from browsers/CORS and gated by constant-time `MEOWACC_INTERNAL_SECRET`.

import type { D1DatabaseLike } from "./worker_d1_edge_read.ts";

export interface InternalD1BridgeEnv {
  DB?: D1DatabaseLike;
  CLOUDFLARE_ACCOUNT_ID?: string;
  CLOUDFLARE_D1_DATABASE_ID?: string;
  MEOWACC_D1_DATABASE_ID?: string;
  MEOWACC_INTERNAL_SECRET?: string;
}

export const INTERNAL_D1_BRIDGE_PREFIX = "/api/_internal/d1";
const MIN_SECRET_LEN = 16;
const MAX_BODY_BYTES = 2 * 1024 * 1024;
const QUERY_PATH_RE =
  /^\/api\/_internal\/d1\/accounts\/([^/]+)\/d1\/database\/([^/]+)\/query$/;

const PRIVATE_BRIDGE_HEADERS: Record<string, string> = {
  "cache-control": "no-store, private",
  "x-robots-tag": "noindex, nofollow",
  "x-meowacc-scope": "internal-d1-bridge",
};

function d1EnvelopeError(message: string, status: number, code = 7500): Response {
  return Response.json(
    {
      success: false,
      errors: [{ code, message }],
      messages: [],
      result: [],
    },
    { status, headers: { ...PRIVATE_BRIDGE_HEADERS } }
  );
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

export async function handleInternalD1BridgeRequest(
  request: Request,
  url: URL,
  env: InternalD1BridgeEnv
): Promise<Response> {
  // Never permit browser-origin requests against the internal D1 bridge.
  if (request.headers.get("origin")) {
    return d1EnvelopeError("browser origin forbidden on internal D1 bridge", 403, 4030);
  }

  if (request.method !== "POST") {
    return d1EnvelopeError("method not allowed", 405, 4050);
  }

  const expectedSecret = env.MEOWACC_INTERNAL_SECRET?.trim() ?? "";
  if (expectedSecret.length < MIN_SECRET_LEN || isPlaceholderSecret(expectedSecret)) {
    return d1EnvelopeError("internal secret not configured", 503, 5030);
  }

  const provided = extractBearerToken(request);
  if (!provided || !(await constantTimeEqualSecret(provided, expectedSecret))) {
    return d1EnvelopeError("unauthorized", 401, 4010);
  }

  if (!env.DB) {
    return d1EnvelopeError("D1 binding unavailable", 503, 5031);
  }

  const match = QUERY_PATH_RE.exec(url.pathname);
  if (!match) {
    return d1EnvelopeError("invalid D1 bridge path", 404, 4040);
  }
  const reqAccountId = decodeURIComponent(match[1]);
  const reqDatabaseId = decodeURIComponent(match[2]);
  const expectedAccountId = env.CLOUDFLARE_ACCOUNT_ID?.trim();
  const expectedDatabaseId = (
    env.CLOUDFLARE_D1_DATABASE_ID ?? env.MEOWACC_D1_DATABASE_ID
  )?.trim();

  if (expectedAccountId && reqAccountId !== expectedAccountId) {
    return d1EnvelopeError("account_id mismatch", 403, 4031);
  }
  if (expectedDatabaseId && reqDatabaseId !== expectedDatabaseId) {
    return d1EnvelopeError("database_id mismatch", 403, 4032);
  }

  const contentLength = Number(request.headers.get("content-length") ?? "0");
  if (Number.isFinite(contentLength) && contentLength > MAX_BODY_BYTES) {
    return d1EnvelopeError("request body too large", 413, 4130);
  }

  const rawBody = await request.text();
  if (rawBody.length > MAX_BODY_BYTES) {
    return d1EnvelopeError("request body too large", 413, 4130);
  }

  let parsed: { sql?: unknown; params?: unknown };
  try {
    parsed = JSON.parse(rawBody) as { sql?: unknown; params?: unknown };
  } catch {
    return d1EnvelopeError("invalid JSON body", 400, 4000);
  }

  const sql = typeof parsed.sql === "string" ? parsed.sql.trim() : "";
  if (!sql) {
    return d1EnvelopeError("sql must be a non-empty string", 400, 4001);
  }
  const params = Array.isArray(parsed.params) ? parsed.params : [];

  try {
    const baseStmt = env.DB.prepare(sql);
    const boundStmt = params.length > 0 ? baseStmt.bind(...params) : baseStmt;
    const result = await boundStmt.all<Record<string, unknown>>();
    const rows = Array.isArray(result?.results) ? result.results : [];
    return Response.json(
      {
        success: true,
        errors: [],
        messages: [],
        result: [
          {
            success: true,
            results: rows,
          },
        ],
      },
      { status: 200, headers: { ...PRIVATE_BRIDGE_HEADERS } }
    );
  } catch (err) {
    const msg = err instanceof Error ? err.message : String(err);
    const isClientSqlError =
      /syntax|constraint|no such table|no such column|datatype|foreign key|unique/i.test(msg);
    return d1EnvelopeError(msg, isClientSqlError ? 400 : 500, 7500);
  }
}
