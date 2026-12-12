// [LAYER: INFRASTRUCTURE]
// Cloudflare Worker + Durable Objects + D1 + R2 + KV + Container Gateway for MEOW/ACC Studio

export interface Env {
  ASSETS: {
    fetch(request: Request): Promise<Response>;
  };
  DB?: D1DatabaseLike;
  ARTIFACTS?: R2BucketLike;
  MANIFEST_CACHE?: KVNamespaceLike;
  SINGLE_FLIGHT?: DurableObjectNamespaceLike;
  MEOWACC_CONTAINER?: DurableObjectNamespaceLike;
  MEOWACC_UPSTREAM_MANIFEST_URL?: string;
  MEOWACC_CORS_ORIGINS?: string;
}

interface D1DatabaseLike {
  prepare(sql: string): { first<T = unknown>(): Promise<T | null> };
}
interface R2BucketLike {
  get(key: string): Promise<unknown>;
}
interface KVNamespaceLike {
  get(key: string): Promise<string | null>;
  put(key: string, value: string, opts?: { expirationTtl?: number }): Promise<void>;
}
interface DurableObjectNamespaceLike {
  idFromName(name: string): unknown;
  get(id: unknown): { fetch(input: Request | string, init?: RequestInit): Promise<Response> };
}

const DEFAULT_UPSTREAM_MANIFEST_URL = "https://releases.heav3ns.com/latest.json";
const MANIFEST_PATH = "/api/releases/heav3ns-code/latest.json";

export function resolveRequestId(request: Request): string {
  const incoming = request.headers.get("x-request-id")?.trim();
  if (incoming && incoming.length <= 128) {
    return incoming;
  }
  return crypto.randomUUID();
}

export function resolveAllowedCorsOrigin(origin: string | null, env: Env): string | null {
  if (!origin) return null;
  const raw = env.MEOWACC_CORS_ORIGINS ?? "https://meowacc.com,https://www.meowacc.com";
  const allowed = raw
    .split(",")
    .map((s) => s.trim())
    .filter(Boolean);
  return allowed.includes(origin) ? origin : null;
}

export function attachSecurityHeaders(resp: Response, reqId: string, durationMs: number, allowOrigin: string | null): Response {
  const hdrs = new Headers(resp.headers);
  hdrs.set("x-request-id", reqId);
  hdrs.set("x-content-type-options", "nosniff");
  hdrs.set("x-frame-options", "DENY");
  hdrs.set("referrer-policy", "strict-origin-when-cross-origin");
  const existingTiming = hdrs.get("server-timing");
  const edgeTiming = `edge;dur=${durationMs.toFixed(2)}`;
  hdrs.set("server-timing", existingTiming ? `${existingTiming}, ${edgeTiming}` : edgeTiming);
  if (allowOrigin) {
    hdrs.set("access-control-allow-origin", allowOrigin);
    hdrs.set("vary", "Origin");
  }
  return new Response(resp.body, {
    status: resp.status,
    statusText: resp.statusText,
    headers: hdrs,
  });
}

export class SingleFlightDO {
  private inflight = new Set<string>();

  async fetch(request: Request): Promise<Response> {
    const url = new URL(request.url);
    if (request.method === "POST" && url.pathname === "/acquire") {
      const body = (await request.json().catch(() => ({}))) as { key?: string };
      const key = body.key ?? "default";
      if (this.inflight.has(key)) {
        return Response.json({ acquired: false }, { status: 409 });
      }
      this.inflight.add(key);
      return Response.json({ acquired: true }, { status: 200 });
    }
    if (request.method === "POST" && url.pathname === "/release") {
      const body = (await request.json().catch(() => ({}))) as { key?: string };
      if (body.key) this.inflight.delete(body.key);
      return Response.json({ released: true }, { status: 200 });
    }
    return Response.json({ error: "not_found" }, { status: 404 });
  }
}

export class MeowaccContainer {
  private readonly ctx: { fetch?: (req: Request) => Promise<Response> };

  constructor(ctx: { fetch?: (req: Request) => Promise<Response> }) {
    this.ctx = ctx;
  }

  async fetch(request: Request): Promise<Response> {
    if (typeof this.ctx.fetch === "function") {
      return this.ctx.fetch(request);
    }
    return Response.json({ error: "container_unavailable" }, { status: 503 });
  }
}

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    const startMs = Date.now();
    const reqId = resolveRequestId(request);
    const url = new URL(request.url);
    const allowOrigin = resolveAllowedCorsOrigin(request.headers.get("origin"), env);

    if (request.method === "OPTIONS" && allowOrigin) {
      return new Response(null, {
        status: 204,
        headers: {
          "access-control-allow-origin": allowOrigin,
          "access-control-allow-methods": "GET, HEAD, POST, OPTIONS",
          "access-control-allow-headers": "content-type, x-request-id, x-meowacc-internal-secret",
          "access-control-max-age": "86400",
          "x-request-id": reqId,
        },
      });
    }

    let resp: Response;
    if (url.pathname === "/healthz") {
      resp = Response.json({ status: "ok", service: "meowacc-edge" }, { status: 200 });
    } else if (url.pathname === "/readyz") {
      let dbOk = true;
      if (env.DB) {
        try {
          await env.DB.prepare("SELECT 1 AS ok").first();
        } catch {
          dbOk = false;
        }
      }
      resp = Response.json(
        { status: dbOk ? "ok" : "degraded", db: dbOk },
        { status: dbOk ? 200 : 503 }
      );
    } else if (
      url.pathname === MANIFEST_PATH &&
      (request.method === "GET" || request.method === "HEAD")
    ) {
      resp = await handleManifestRequest(request, env);
    } else if (url.pathname.startsWith("/api/")) {
      if (env.MEOWACC_CONTAINER) {
        const id = env.MEOWACC_CONTAINER.idFromName("primary");
        const stub = env.MEOWACC_CONTAINER.get(id);
        resp = await stub.fetch(request);
      } else {
        resp = Response.json(
          { error: "backend_container_not_configured", path: url.pathname },
          { status: 503, headers: { "cache-control": "no-store" } }
        );
      }
    } else {
      resp = await env.ASSETS.fetch(request);
    }

    return attachSecurityHeaders(resp, reqId, Date.now() - startMs, allowOrigin);
  },
};

async function handleManifestRequest(request: Request, env: Env): Promise<Response> {
  const isHead = request.method === "HEAD";
  if (!isHead && env.MANIFEST_CACHE) {
    const cached = await env.MANIFEST_CACHE.get("heav3ns-code:latest").catch(() => null);
    if (cached) {
      return new Response(cached, {
        status: 200,
        headers: {
          "content-type": "application/json; charset=utf-8",
          "cache-control": "public, max-age=60, must-revalidate",
          "x-manifest-cache": "HIT",
        },
      });
    }
  }

  const upstreamUrl = env.MEOWACC_UPSTREAM_MANIFEST_URL ?? DEFAULT_UPSTREAM_MANIFEST_URL;
  try {
    const upstream = await fetch(upstreamUrl, {
      headers: { Accept: "application/json" },
    });
    if (!upstream.ok) {
      return Response.json(
        { error: "upstream_error", status: upstream.status },
        { status: 502, headers: { "cache-control": "no-store" } }
      );
    }
    const body = isHead ? null : await upstream.text();
    if (body && env.MANIFEST_CACHE) {
      await env.MANIFEST_CACHE.put("heav3ns-code:latest", body, { expirationTtl: 60 }).catch(() => {});
    }
    return new Response(body, {
      status: 200,
      headers: {
        "content-type": "application/json; charset=utf-8",
        "cache-control": "public, max-age=60, must-revalidate",
        "x-manifest-cache": "MISS",
      },
    });
  } catch {
    return Response.json(
      { error: "upstream_unreachable" },
      { status: 502, headers: { "cache-control": "no-store" } }
    );
  }
}
