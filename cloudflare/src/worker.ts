// [LAYER: INFRASTRUCTURE]
// Cloudflare Worker + Durable Objects + D1 + R2 + KV + Container Gateway for MEOW/ACC Studio
import {
  INTERNAL_D1_BRIDGE_PREFIX,
  handleInternalD1BridgeRequest,
} from "./worker_d1_bridge.ts";
import {
  INTERNAL_R2_BRIDGE_PREFIX,
  handleInternalR2BridgeRequest,
  type InternalR2BucketLike,
} from "./worker_r2_bridge.ts";
import {
  type D1DatabaseLike,
  syncPublishedRevisionToD1,
  tryEdgeReadGlxbShardsFromD1,
  tryEdgeReadScheduleFromD1,
} from "./worker_d1_edge_read.ts";
import {
  ADMIN_SOVEREIGN_TELEMETRY_PREFIX,
  handleAdminSovereignTelemetryRequest,
  type SovereignR2BucketLike,
} from "./worker_sovereign_telemetry.ts";
import {
  ARENA_API_PREFIX,
  handleArenaEdgeRequest,
  sweepArenaShuttlesOnCron,
} from "./worker_arena.ts";

export interface Env {
  ASSETS: {
    fetch(request: Request): Promise<Response>;
  };
  DB?: D1DatabaseLike;
  ARTIFACTS?: InternalR2BucketLike;
  SOVEREIGN_TELEMETRY_BUCKET?: SovereignR2BucketLike;
  MANIFEST_CACHE?: KVNamespaceLike;
  SINGLE_FLIGHT?: DurableObjectNamespaceLike;
  MEOWACC_CONTAINER?: DurableObjectNamespaceLike;
  CLOUDFLARE_ACCOUNT_ID?: string;
  CLOUDFLARE_D1_DATABASE_ID?: string;
  MEOWACC_D1_DATABASE_ID?: string;
  CLOUDFLARE_D1_API_TOKEN?: string;
  CLOUDFLARE_API_TOKEN?: string;
  CLOUDFLARE_API_BASE_URL?: string;
  MEOWACC_R2_BRIDGE_URL?: string;
  MEOWACC_R2_BRIDGE_TOKEN?: string;
  MEOWACC_WAL_COMPACTION_THRESHOLD?: string;
  MEOWACC_D1_MIRROR_QUEUE_CAP?: string;
  MEOWACC_UPSTREAM_MANIFEST_URL?: string;
  MEOWACC_HEAV3NS_CODE_MANIFEST_URL?: string;
  MEOWACC_CORS_ORIGINS?: string;
  MEOWACC_PUBLIC_ORIGIN?: string;
  MEOWACC_PUBLIC_URL?: string;
  MEOWACC_ALLOWED_REDIRECT_ORIGINS?: string;
  MEOWACC_INTERNAL_SECRET?: string;
  MEOWACC_OAUTH_STATE_SECRET?: string;
  MEOWACC_GOOGLE_CLIENT_ID?: string;
  GOOGLE_OAUTH_CLIENT_ID?: string;
  GOOGLE_CLIENT_ID?: string;
  MEOWACC_GOOGLE_CLIENT_SECRET?: string;
  GOOGLE_OAUTH_CLIENT_SECRET?: string;
  GOOGLE_CLIENT_SECRET?: string;
  MEOWACC_GOOGLE_REDIRECT_URI?: string;
  GOOGLE_REDIRECT_URI?: string;
  MEOWACC_PRO_API_KEY?: string;
  MEOWACC_R2_CACHE_MB?: string;
  MEOWACC_RANKINGS_CADENCE_SECS?: string;
  MEOWACC_FAST_SYNC_SECS?: string;
  LOCAL_CONTAINER_URL?: string;
  STRIPE_SECRET_KEY?: string;
  STRIPE_WEBHOOK_SECRET?: string;
  ARENA_STRIPE_WEBHOOK_SECRET?: string;
  ARENA_STRIPE_API_BASE?: string;
}

interface KVNamespaceLike {
  get(key: string): Promise<string | null>;
  put(key: string, value: string, opts?: { expirationTtl?: number }): Promise<void>;
  delete?(key: string): Promise<void>;
}
interface DurableObjectNamespaceLike {
  idFromName(name: string): unknown;
  get(id: unknown): { fetch(input: Request | string, init?: RequestInit): Promise<Response> };
}
interface ContainerTcpPort {
  fetch(input: Request | string, init?: RequestInit): Promise<Response>;
}
interface ContainerControl {
  readonly running: boolean;
  start(options?: { enableInternet?: boolean; env?: Record<string, string> }): Promise<void> | void;
  getTcpPort?(port: number): ContainerTcpPort;
  fetch?(request: Request): Promise<Response>;
}
interface ContainerDurableObjectState {
  container?: ContainerControl;
  fetch?: (req: Request) => Promise<Response>;
}

const DEFAULT_UPSTREAM_MANIFEST_URL = "https://releases.heav3ns.com/latest.json";
const MANIFEST_PATH = "/api/releases/heav3ns-code/latest.json";

const CONTAINER_FORWARDED_ENV_KEYS = [
  "CLOUDFLARE_ACCOUNT_ID",
  "CLOUDFLARE_D1_DATABASE_ID",
  "MEOWACC_D1_DATABASE_ID",
  "CLOUDFLARE_D1_API_TOKEN",
  "CLOUDFLARE_API_TOKEN",
  "CLOUDFLARE_API_BASE_URL",
  "MEOWACC_R2_BRIDGE_URL",
  "MEOWACC_R2_BRIDGE_TOKEN",
  "MEOWACC_WAL_COMPACTION_THRESHOLD",
  "MEOWACC_D1_MIRROR_QUEUE_CAP",
  "MEOWACC_UPSTREAM_MANIFEST_URL",
  "MEOWACC_HEAV3NS_CODE_MANIFEST_URL",
  "MEOWACC_CORS_ORIGINS",
  "MEOWACC_PUBLIC_ORIGIN",
  "MEOWACC_PUBLIC_URL",
  "MEOWACC_ALLOWED_REDIRECT_ORIGINS",
  "MEOWACC_INTERNAL_SECRET",
  "MEOWACC_OAUTH_STATE_SECRET",
  "MEOWACC_GOOGLE_CLIENT_ID",
  "GOOGLE_OAUTH_CLIENT_ID",
  "GOOGLE_CLIENT_ID",
  "MEOWACC_GOOGLE_CLIENT_SECRET",
  "GOOGLE_OAUTH_CLIENT_SECRET",
  "GOOGLE_CLIENT_SECRET",
  "MEOWACC_GOOGLE_REDIRECT_URI",
  "GOOGLE_REDIRECT_URI",
  "MEOWACC_PRO_API_KEY",
  "MEOWACC_R2_CACHE_MB",
  "MEOWACC_RANKINGS_CADENCE_SECS",
  "MEOWACC_FAST_SYNC_SECS",
] as const;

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

export function attachSecurityHeaders(
  resp: Response,
  reqId: string,
  durationMs: number,
  allowOrigin: string | null
): Response {
  const hdrs = new Headers(resp.headers);
  hdrs.set("x-request-id", reqId);
  hdrs.set("x-content-type-options", "nosniff");
  hdrs.set("x-frame-options", "DENY");
  hdrs.set("referrer-policy", "strict-origin-when-cross-origin");
  hdrs.set("strict-transport-security", "max-age=31536000; includeSubDomains");
  hdrs.set("permissions-policy", "camera=(), microphone=(), geolocation=(), interest-cohort=()");
  if (
    (hdrs.get("content-type") ?? "")
      .toLowerCase()
      .includes("text/event-stream")
  ) {
    hdrs.set("cache-control", "no-cache, no-transform");
    hdrs.set("x-accel-buffering", "no");
  }
  const existingTiming = hdrs.get("server-timing");
  const edgeTiming = `edge;dur=${durationMs.toFixed(2)}`;
  hdrs.set("server-timing", existingTiming ? `${existingTiming}, ${edgeTiming}` : edgeTiming);
  if (allowOrigin) {
    hdrs.set("access-control-allow-origin", allowOrigin);
    hdrs.set("access-control-allow-credentials", "true");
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
  private bootPromise: Promise<void> | null = null;
  private tcpPort: ContainerTcpPort | null = null;
  private ready = false;
  private readonly state: ContainerDurableObjectState;
  private readonly env: Env;

  constructor(state: ContainerDurableObjectState, env: Env = {} as Env) {
    this.state = state;
    this.env = env;
  }

  private buildForwardedHeaders(request: Request, incoming: URL): Headers {
    const fwdHeaders = new Headers(request.headers);
    const rawForwardedHost = fwdHeaders.get("x-forwarded-host")?.split(",")[0]?.trim().toLowerCase();
    if (!this.env.LOCAL_CONTAINER_URL || !rawForwardedHost || rawForwardedHost !== incoming.host.toLowerCase()) {
      fwdHeaders.set("x-forwarded-host", incoming.host);
    }
    if (!this.env.LOCAL_CONTAINER_URL || !fwdHeaders.has("x-forwarded-proto")) {
      fwdHeaders.set("x-forwarded-proto", incoming.protocol.replace(/:$/, "") || "https");
    }
    return fwdHeaders;
  }

  private buildForwardedRequest(request: Request, signal?: AbortSignal): Request {
    const incoming = new URL(request.url);
    const fwdHeaders = this.buildForwardedHeaders(request, incoming);
    const targetUrl = new URL(incoming.toString());
    targetUrl.protocol = "http:";
    const hasBody = request.method !== "GET" && request.method !== "HEAD";
    const init: RequestInit & { duplex?: "half" } = {
      method: request.method,
      headers: fwdHeaders,
      body: hasBody ? request.body : undefined,
      redirect: "manual",
      ...(signal ? { signal } : {}),
    };
    if (hasBody && request.body) {
      init.duplex = "half";
    }
    return new Request(targetUrl.toString(), init);
  }

  private getCachedTcpPort(container: ContainerControl): ContainerTcpPort {
    if (!this.tcpPort) {
      if (typeof container.getTcpPort !== "function") {
        throw new Error("MeowaccContainer missing getTcpPort binding");
      }
      this.tcpPort = container.getTcpPort(8080);
    }
    return this.tcpPort;
  }

  private async ensureBooted(container: ContainerControl): Promise<void> {
    if (this.bootPromise) {
      await this.bootPromise;
      return;
    }
    if (container.running && this.ready) return;
    this.ready = false;
    this.bootPromise = (async () => {
      this.tcpPort = null;
      const envMap: Record<string, string> = {
        MEOWACC_CLOUDFLARE: "1",
        MEOWACC_BIND: "0.0.0.0:8080",
      };
      for (const key of CONTAINER_FORWARDED_ENV_KEYS) {
        const val = this.env[key];
        if (val) {
          envMap[key] = val;
        }
      }
      // Zero-config D1 persistence: if no external Cloudflare API token secret was provisioned,
      // automatically bridge the container to this Worker's native `env.DB` binding using the
      // already-provisioned `MEOWACC_INTERNAL_SECRET` so accounts, orgs, sessions, and billing
      // always persist durably in Cloudflare D1.
      const hasExplicitD1Token = Boolean(
        envMap["CLOUDFLARE_D1_API_TOKEN"] || envMap["CLOUDFLARE_API_TOKEN"]
      );
      if (
        !hasExplicitD1Token &&
        this.env.DB &&
        this.env.MEOWACC_INTERNAL_SECRET &&
        envMap["CLOUDFLARE_ACCOUNT_ID"] &&
        (envMap["CLOUDFLARE_D1_DATABASE_ID"] || envMap["MEOWACC_D1_DATABASE_ID"])
      ) {
        const bridgeOrigin = (
          this.env.MEOWACC_PUBLIC_URL ||
          this.env.MEOWACC_PUBLIC_ORIGIN ||
          "https://meowacc.com"
        ).replace(/\/+$/, "");
        if (!envMap["CLOUDFLARE_API_BASE_URL"]) {
          envMap["CLOUDFLARE_API_BASE_URL"] = `${bridgeOrigin}${INTERNAL_D1_BRIDGE_PREFIX}`;
        }
        envMap["CLOUDFLARE_D1_API_TOKEN"] = this.env.MEOWACC_INTERNAL_SECRET;
      }
      // Zero-config Cloudflare R2 persistence: bridge `R2ObjectStore` to this Worker's native
      // `env.ARTIFACTS` (`meowacc-r2`) binding so sealed telemetry shards survive restarts.
      if (!envMap["MEOWACC_R2_BRIDGE_URL"] && this.env.ARTIFACTS && this.env.MEOWACC_INTERNAL_SECRET) {
        const bridgeOrigin = (
          this.env.MEOWACC_PUBLIC_URL ||
          this.env.MEOWACC_PUBLIC_ORIGIN ||
          "https://meowacc.com"
        ).replace(/\/+$/, "");
        envMap["MEOWACC_R2_BRIDGE_URL"] = `${bridgeOrigin}${INTERNAL_R2_BRIDGE_PREFIX}`;
        envMap["MEOWACC_R2_BRIDGE_TOKEN"] = this.env.MEOWACC_INTERNAL_SECRET;
      }
      if (!container.running) {
        try {
          await container.start({ enableInternet: true, env: envMap });
        } catch (err) {
          const msg = err instanceof Error ? err.message : String(err);
          if (!container.running && !/already running/i.test(msg)) {
            throw err;
          }
        }
      }
      const tcp = this.getCachedTcpPort(container);
      const backoffMs = [25, 50, 75, 100, 150, 200];
      const deadlineMs = Date.now() + 20_000;
      let booted = false;
      for (let attempt = 0; attempt < 90 && Date.now() < deadlineMs; attempt++) {
        try {
          const probe = await tcp.fetch("http://container/healthz", {
            signal: AbortSignal.timeout(2_500),
          });
          const ok = probe.ok;
          void probe.body?.cancel();
          if (ok) {
            booted = true;
            break;
          }
        } catch {
          // Wait for Rust axum listener startup on :8080.
        }
        const delay = backoffMs[Math.min(attempt, backoffMs.length - 1)];
        await new Promise((r) => setTimeout(r, delay));
      }
      if (!booted) {
        this.tcpPort = null;
        this.ready = false;
        throw new Error("MeowaccContainer failed readiness /healthz check");
      }
      this.ready = true;
    })().finally(() => {
      this.bootPromise = null;
    });
    await this.bootPromise;
  }

  async fetch(request: Request): Promise<Response> {
    const container = this.state.container;
    if (container) {
      if (typeof container.getTcpPort === "function") {
        const method = request.method.toUpperCase();
        const canRetryEviction = method === "GET" || method === "HEAD";
        const tBoot = Date.now();
        await this.ensureBooted(container);
        const bootDurMs = Date.now() - tBoot;
        const activePort = this.getCachedTcpPort(container);
        const tProxy = Date.now();
        const isTransientEvictionStatus = (status: number) =>
          status === 502 || status === 503 || status === 504;
        const resetPortIfCurrent = () => {
          if (this.tcpPort === activePort) {
            this.tcpPort = null;
            this.ready = false;
          }
        };
        const withContainerTiming = (resp: Response, retried: boolean): Response => {
          const hdrs = new Headers(resp.headers);
          const existing = hdrs.get("server-timing");
          const cTiming = `c_boot;dur=${bootDurMs}, c_proxy;dur=${Date.now() - tProxy}`;
          hdrs.set("server-timing", existing ? `${existing}, ${cTiming}` : cTiming);
          if (retried) {
            hdrs.set("x-meowacc-container-retry", "1");
          }
          return new Response(resp.body, {
            status: resp.status,
            statusText: resp.statusText,
            headers: hdrs,
          });
        };

        try {
          const firstResp = await activePort.fetch(this.buildForwardedRequest(request, request.signal));
          if (canRetryEviction && isTransientEvictionStatus(firstResp.status) && !request.signal?.aborted) {
            void firstResp.body?.cancel();
            resetPortIfCurrent();
            await this.ensureBooted(container);
            const retryResp = await this.getCachedTcpPort(container).fetch(
              this.buildForwardedRequest(request, request.signal)
            );
            return withContainerTiming(retryResp, true);
          }
          return withContainerTiming(firstResp, false);
        } catch (err) {
          resetPortIfCurrent();
          if (canRetryEviction && !request.signal?.aborted) {
            await this.ensureBooted(container);
            const retryPort = this.getCachedTcpPort(container);
            const retryResp = await retryPort.fetch(this.buildForwardedRequest(request, request.signal));
            return withContainerTiming(retryResp, true);
          }
          throw err;
        }
      }
      if (typeof container.fetch === "function") {
        return container.fetch(this.buildForwardedRequest(request));
      }
    }

    if (this.env.LOCAL_CONTAINER_URL) {
      const incoming = new URL(request.url);
      const fwdHeaders = this.buildForwardedHeaders(request, incoming);
      const targetBase = this.env.LOCAL_CONTAINER_URL.replace(/\/+$/, "");
      const targetUrl = `${targetBase}${incoming.pathname}${incoming.search}`;
      const hasBody = request.method !== "GET" && request.method !== "HEAD";
      return fetch(
        new Request(targetUrl, {
          method: request.method,
          headers: fwdHeaders,
          body: hasBody ? request.body : undefined,
          redirect: "manual",
        })
      );
    }

    if (typeof this.state.fetch === "function") {
      return this.state.fetch(request);
    }
    return Response.json({ error: "container_unavailable" }, { status: 503 });
  }
}

export default {
  async fetch(
    request: Request,
    env: Env,
    ctx?: { waitUntil(promise: Promise<unknown>): void }
  ): Promise<Response> {
    const startMs = Date.now();
    const reqId = resolveRequestId(request);
    const url = new URL(request.url);

    // Private internal Worker-to-Container D1 bridge: NEVER exposed to frontend/CORS.
    if (
      url.pathname === INTERNAL_D1_BRIDGE_PREFIX ||
      url.pathname.startsWith(`${INTERNAL_D1_BRIDGE_PREFIX}/`)
    ) {
      const d1Resp = await handleInternalD1BridgeRequest(request, url, env);
      return attachSecurityHeaders(d1Resp, reqId, Date.now() - startMs, null);
    }

    // Private internal Worker-to-Container R2 bridge: NEVER exposed to frontend/CORS.
    if (
      url.pathname === INTERNAL_R2_BRIDGE_PREFIX ||
      url.pathname.startsWith(`${INTERNAL_R2_BRIDGE_PREFIX}/`)
    ) {
      const r2Resp = await handleInternalR2BridgeRequest(request, url, env);
      return attachSecurityHeaders(r2Resp, reqId, Date.now() - startMs, null);
    }

    // Backend & admin-only sovereign telemetry bucket routes: NEVER exposed to frontend/CORS.
    if (
      url.pathname === ADMIN_SOVEREIGN_TELEMETRY_PREFIX ||
      url.pathname.startsWith(`${ADMIN_SOVEREIGN_TELEMETRY_PREFIX}/`)
    ) {
      const adminResp = await handleAdminSovereignTelemetryRequest(request, url, env);
      return attachSecurityHeaders(adminResp, reqId, Date.now() - startMs, null);
    }

    const allowOrigin = resolveAllowedCorsOrigin(request.headers.get("origin"), env);

    if (
      request.method === "OPTIONS" &&
      (url.pathname === "/mcp" ||
        url.pathname === "/.well-known/mcp.json" ||
        url.pathname.startsWith(`${ARENA_API_PREFIX}/`))
    ) {
      return new Response(null, {
        status: 204,
        headers: {
          "access-control-allow-origin": "*",
          "access-control-allow-methods": "GET, POST, OPTIONS",
          "access-control-allow-headers":
            "content-type, accept, authorization, idempotency-key, mcp-session-id, mcp-protocol-version, x-meowacc-harness, x-meowacc-provider, x-meowacc-model, x-meowacc-desk-key, x-meowacc-internal-secret, stripe-signature",
          "access-control-max-age": "86400",
          "x-request-id": reqId,
        },
      });
    }

    if (request.method === "OPTIONS" && allowOrigin) {
      return new Response(null, {
        status: 204,
        headers: {
          "access-control-allow-origin": allowOrigin,
          "access-control-allow-credentials": "true",
          "access-control-allow-methods": "GET, HEAD, POST, PUT, PATCH, DELETE, OPTIONS",
          "access-control-allow-headers":
            "authorization, content-type, idempotency-key, x-request-id, x-meowacc-internal-secret, x-meowacc-desk-key, x-heav3ns-payload-sha256, x-heav3ns-schema, x-heav3ns-batch-count",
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
      url.pathname === ARENA_API_PREFIX ||
      url.pathname.startsWith(`${ARENA_API_PREFIX}/`)
    ) {
      resp = await handleArenaEdgeRequest(request, url, env);
    } else if (
      url.pathname === MANIFEST_PATH &&
      (request.method === "GET" || request.method === "HEAD")
    ) {
      resp = await handleManifestRequest(request, env);
    } else if (url.pathname === "/api/rankings/shards" && (request.method === "GET" || request.method === "HEAD")) {
      const edgeResp = await tryEdgeReadGlxbShardsFromD1(request, env.DB);
      if (edgeResp) {
        resp = edgeResp;
      } else if (env.MEOWACC_CONTAINER) {
        const id = env.MEOWACC_CONTAINER.idFromName("primary");
        const stub = env.MEOWACC_CONTAINER.get(id);
        resp = await stub.fetch(request);
      } else {
        resp = Response.json(
          { error: "backend_container_not_configured", path: url.pathname },
          { status: 503, headers: { "cache-control": "no-store" } }
        );
      }
    } else if (
      url.pathname === "/mcp" ||
      url.pathname === "/mcp/.well-known/oauth-protected-resource" ||
      url.pathname === "/.well-known/mcp.json" ||
      url.pathname === "/.well-known/oauth-protected-resource" ||
      url.pathname.startsWith("/.well-known/oauth-protected-resource/") ||
      url.pathname === "/.well-known/oauth-authorization-server" ||
      url.pathname === "/.well-known/openid-configuration" ||
      url.pathname.startsWith("/oauth/")
    ) {
      if (env.MEOWACC_CONTAINER) {
        const id = env.MEOWACC_CONTAINER.idFromName("primary");
        const stub = env.MEOWACC_CONTAINER.get(id);
        resp = await stub.fetch(request);
        if (
          resp.ok &&
          request.method === "POST" &&
          resp.headers.get("x-meowacc-telemetry-mutated") === "1"
        ) {
          await purgeMarketEdgeCache(env.MANIFEST_CACHE);
          await purgeCreditWatchEdgeCache(env.MANIFEST_CACHE);
        }
      } else {
        resp = Response.json(
          { error: "backend_container_not_configured", path: url.pathname },
          { status: 503, headers: { "cache-control": "no-store" } }
        );
      }
    } else if (
      url.pathname.startsWith("/api/market/v1/") &&
      url.pathname !== "/api/market/v1/stream" &&
      (request.method === "GET" || request.method === "HEAD")
    ) {
      resp = await handleMarketEdgeRequest(request, url, env, ctx);
    } else if (
      url.pathname.startsWith("/api/creditwatch/v1/") &&
      (request.method === "GET" || request.method === "HEAD")
    ) {
      resp = await handleCreditWatchEdgeRequest(request, url, env, ctx);
    } else if (
      (url.pathname === "/api/chess/v1/leaderboard" || url.pathname === "/api/chess/v1/overview") &&
      (request.method === "GET" || request.method === "HEAD")
    ) {
      resp = await handleChessEdgeRequest(request, url, env);
    } else if (url.pathname.startsWith("/api/")) {
      if (env.MEOWACC_CONTAINER) {
        const id = env.MEOWACC_CONTAINER.idFromName("primary");
        const stub = env.MEOWACC_CONTAINER.get(id);
        resp = await stub.fetch(request);
        if (
          resp.ok &&
          request.method === "POST" &&
          (url.pathname === "/api/telemetry/ingest" ||
            url.pathname === "/api/account/insights/sessions/ingest" ||
            url.pathname === "/api/rankings/publish" ||
            url.pathname === "/api/rankings/sync-heav3ns")
        ) {
          await purgeMarketEdgeCache(env.MANIFEST_CACHE);
          await purgeCreditWatchEdgeCache(env.MANIFEST_CACHE);
        } else if (
          resp.ok &&
          request.method === "POST" &&
          url.pathname.startsWith("/api/creditwatch/v1/")
        ) {
          await purgeCreditWatchEdgeCache(env.MANIFEST_CACHE);
        } else if (
          resp.ok &&
          request.method === "POST" &&
          url.pathname.startsWith("/api/chess/v1/")
        ) {
          await purgeChessEdgeCache(env.MANIFEST_CACHE);
        }
        if (
          resp.status >= 500 &&
          url.pathname === "/api/rankings/schedule" &&
          request.method === "GET"
        ) {
          const d1Fallback = await tryEdgeReadScheduleFromD1(request, env.DB);
          if (d1Fallback) resp = d1Fallback;
        }
      } else if (url.pathname === "/api/rankings/schedule" && request.method === "GET") {
        const d1Fallback = await tryEdgeReadScheduleFromD1(request, env.DB);
        resp =
          d1Fallback ??
          Response.json(
            { error: "backend_container_not_configured", path: url.pathname },
            { status: 503, headers: { "cache-control": "no-store" } }
          );
      } else {
        resp = Response.json(
          { error: "backend_container_not_configured", path: url.pathname },
          { status: 503, headers: { "cache-control": "no-store" } }
        );
      }
    } else {
      resp = await env.ASSETS.fetch(request);
      if (resp.ok && (url.pathname.endsWith(".jsonb") || url.pathname.endsWith(".glxb"))) {
        const hdrs = new Headers(resp.headers);
        hdrs.set("content-type", "application/octet-stream");
        hdrs.set("cache-control", "public, max-age=60, must-revalidate");
        resp = new Response(resp.body, {
          status: resp.status,
          statusText: resp.statusText,
          headers: hdrs,
        });
      }
    }

    return attachSecurityHeaders(resp, reqId, Date.now() - startMs, allowOrigin);
  },

  async scheduled(
    controller: { cron: string; scheduledTime: number },
    env: Env,
    ctx?: { waitUntil(promise: Promise<unknown>): void }
  ): Promise<void> {
    const run = (async () => {
      // Sweep expired MA-003 Agent Arena soft holds, seal past-cutoff shuttles & enforce zero-overdraft launch gate
      await sweepArenaShuttlesOnCron(env, Date.now()).catch((err) => {
        console.error("[meowacc:arena-cron] sweep failed:", err);
      });
      if (!env.MEOWACC_CONTAINER) {
        return;
      }
      const id = env.MEOWACC_CONTAINER.idFromName("primary");
      const stub = env.MEOWACC_CONTAINER.get(id);
      const headers: Record<string, string> = {
        "content-type": "application/json",
        "x-request-id": `cron-${controller.scheduledTime}`,
      };
      if (env.MEOWACC_INTERNAL_SECRET) {
        headers["x-meowacc-internal-secret"] = env.MEOWACC_INTERNAL_SECRET;
      }
      const baseOrigin = env.MEOWACC_PUBLIC_ORIGIN ?? "https://meowacc.com";
      const resp = await stub.fetch(
        new Request(`${baseOrigin.replace(/\/+$/, "")}/api/rankings/publish`, {
          method: "POST",
          headers,
          body: JSON.stringify({ trigger: `cron:${controller.cron}` }),
        })
      );
      if (resp.ok) {
        const payload = await resp.text().catch(() => "");
        if (payload) {
          await syncPublishedRevisionToD1(env.DB, payload);
          if (env.MANIFEST_CACHE) {
            await env.MANIFEST_CACHE.put("rankings:schedule:latest", payload, {
              expirationTtl: 1800,
            }).catch(() => {});
            await purgeMarketEdgeCache(env.MANIFEST_CACHE);
            await purgeCreditWatchEdgeCache(env.MANIFEST_CACHE);
            // Pre-warm primary market & creditwatch KV snapshots while container is already awake
            const warmBase = baseOrigin.replace(/\/+$/, "");
            await Promise.all([
              handleMarketEdgeRequest(
                new Request(`${warmBase}/api/market/v1/snapshot`, { method: "GET" }),
                new URL(`${warmBase}/api/market/v1/snapshot`),
                env,
                ctx
              ).catch(() => {}),
              handleCreditWatchEdgeRequest(
                new Request(`${warmBase}/api/creditwatch/v1/overview`, { method: "GET" }),
                new URL(`${warmBase}/api/creditwatch/v1/overview`),
                env,
                ctx
              ).catch(() => {}),
            ]);
          }
        }
      }
    })();
    if (ctx && typeof ctx.waitUntil === "function") {
      ctx.waitUntil(run);
    } else {
      await run;
    }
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

interface CachedMarketEnvelope {
  body: string;
  etag?: string | null;
  contentType?: string;
  storedAtMs?: number;
}

const MARKET_EPOCH_KEY = "market:v1:epoch";
const MARKET_KV_TTL_SECS = 86_400;
const MARKET_FRESH_MS = 30_000;
const MARKET_BADGE_FRESH_MS = 60_000;
const SOFT_UPSTREAM_TIMEOUT_MS = 2_500;
const MARKET_LEGACY_PURGE_KEYS = [
  "market:v1:/api/market/v1/snapshot",
  "market:v1:/api/market/v1/global",
  "market:v1:/api/market/v1/assets",
  "market:v1:/api/market/v1/providers",
  "market:v1:/api/market/v1/categories",
];

let localMarketEpochSeq = 0;
// Single-flight in-isolate refresh coalescing: prevents thundering herd wakes on stale KV hits.
const inFlightEdgeRefresh = new Map<string, Promise<void>>();

function coalesceEdgeRefresh(
  key: string,
  fn: () => Promise<unknown>
): Promise<void> {
  const existing = inFlightEdgeRefresh.get(key);
  if (existing) return existing;
  const p = Promise.resolve()
    .then(fn)
    .then(() => undefined)
    .catch(() => undefined)
    .finally(() => {
      inFlightEdgeRefresh.delete(key);
    });
  inFlightEdgeRefresh.set(key, p);
  return p;
}

async function raceWithSoftTimeout<T>(
  work: Promise<T>,
  timeoutMs: number
): Promise<{ timedOut: true } | { timedOut: false; value: T }> {
  let timer: ReturnType<typeof setTimeout> | null = null;
  const timeoutPromise = new Promise<{ timedOut: true }>((resolve) => {
    timer = setTimeout(() => {
      timer = null;
      resolve({ timedOut: true });
    }, timeoutMs);
  });
  try {
    return await Promise.race([
      work.then((value) => ({ timedOut: false as const, value })),
      timeoutPromise,
    ]);
  } finally {
    if (timer !== null) {
      clearTimeout(timer);
    }
  }
}

/**
 * O(1) atomic edge cache invalidation across EVERY dynamic `/api/market/v1/*` route
 * (`/snapshot`, `/assets/:slug`, `/providers/:id`, `/categories`, `/badge/*`, and `?window=*`)
 * by advancing a monotonic KV epoch token.
 */
async function purgeMarketEdgeCache(kv?: KVNamespaceLike): Promise<void> {
  if (!kv) return;
  localMarketEpochSeq += 1;
  const nextEpoch = `${Date.now()}-${localMarketEpochSeq}`;
  await kv.put(MARKET_EPOCH_KEY, nextEpoch, { expirationTtl: 86_400 }).catch(() => {});
  if (typeof kv.delete === "function") {
    await Promise.all(MARKET_LEGACY_PURGE_KEYS.map((k) => kv.delete!(k).catch(() => {})));
  }
}

function normalizeEtagValue(raw: string | null): string {
  return (raw ?? "").trim().replace(/^W\//i, "");
}

function parseCachedEnvelope(
  rawCached: string,
  defaultContentType: string
): CachedMarketEnvelope {
  let body = rawCached;
  let etag: string | null = null;
  let contentType = defaultContentType;
  let storedAtMs: number | undefined;
  try {
    const parsed = JSON.parse(rawCached) as Partial<CachedMarketEnvelope>;
    if (typeof parsed.body === "string") {
      body = parsed.body;
      etag = parsed.etag ?? null;
      if (parsed.contentType) contentType = parsed.contentType;
      if (typeof parsed.storedAtMs === "number" && Number.isFinite(parsed.storedAtMs)) {
        storedAtMs = parsed.storedAtMs;
      }
    }
  } catch {
    // Legacy raw string cache entry
  }
  return { body, etag, contentType, storedAtMs };
}

function shouldCacheMarketEdgeBody(isBadge: boolean, body: string): boolean {
  if (body.length === 0 || body.length > 2_000_000) return false;
  if (isBadge) return true;
  // Never poison edge KV with an unhydrated cold-boot response that reports 0 observed turns.
  try {
    const parsed = JSON.parse(body) as {
      schedule?: { observed_turns?: number };
    };
    if (parsed?.schedule && typeof parsed.schedule.observed_turns === "number") {
      return parsed.schedule.observed_turns > 0;
    }
  } catch {
    return false;
  }
  return true;
}

async function handleMarketEdgeRequest(
  request: Request,
  url: URL,
  env: Env,
  ctx?: { waitUntil(promise: Promise<unknown>): void }
): Promise<Response> {
  const isHead = request.method === "HEAD";
  const epoch = env.MANIFEST_CACHE
    ? ((await env.MANIFEST_CACHE.get(MARKET_EPOCH_KEY).catch(() => null)) ?? "0")
    : "0";
  const cacheKey = `market:v1:e${epoch}:${url.pathname}${url.search}`;
  const lkgKey = `market:v1:lkg:${url.pathname}${url.search}`;
  const isBadge =
    url.pathname.startsWith("/api/market/v1/badge/") ||
    url.pathname === "/api/market/v1/ticker.svg";
  const defaultContentType = isBadge
    ? "image/svg+xml; charset=utf-8"
    : "application/json; charset=utf-8";
  const freshMs = isBadge ? MARKET_BADGE_FRESH_MS : MARKET_FRESH_MS;
  const cacheControl = isBadge
    ? "public, max-age=60, stale-while-revalidate=300"
    : "public, max-age=15, stale-while-revalidate=60";

  const refreshMarketUpstream = async (): Promise<Response | null> => {
    if (!env.MEOWACC_CONTAINER) return null;
    const id = env.MEOWACC_CONTAINER.idFromName("primary");
    const stub = env.MEOWACC_CONTAINER.get(id);
    const upstream = await stub.fetch(
      new Request(url.toString(), {
        method: "GET",
        headers: { accept: request.headers.get("accept") ?? "*/*" },
      })
    );
    if (upstream.status === 200 && env.MANIFEST_CACHE) {
      const body = await upstream.text();
      const etag = upstream.headers.get("etag");
      const contentType = upstream.headers.get("content-type") ?? defaultContentType;
      if (shouldCacheMarketEdgeBody(isBadge, body)) {
        const envelope: CachedMarketEnvelope = {
          body,
          etag,
          contentType,
          storedAtMs: Date.now(),
        };
        const serialized = JSON.stringify(envelope);
        await Promise.all([
          env.MANIFEST_CACHE.put(cacheKey, serialized, {
            expirationTtl: MARKET_KV_TTL_SECS,
          }).catch(() => {}),
          env.MANIFEST_CACHE.put(lkgKey, serialized, {
            expirationTtl: MARKET_KV_TTL_SECS,
          }).catch(() => {}),
        ]);
      }
      return new Response(body, { status: 200, headers: upstream.headers });
    }
    return upstream;
  };

  if (!isHead && env.MANIFEST_CACHE) {
    const rawCached = await env.MANIFEST_CACHE.get(cacheKey).catch(() => null);
    if (rawCached) {
      const { body, etag, contentType, storedAtMs } = parseCachedEnvelope(
        rawCached,
        defaultContentType
      );
      const isStale =
        typeof storedAtMs === "number" && Date.now() - storedAtMs > freshMs;

      if (isStale && ctx && typeof ctx.waitUntil === "function" && env.MEOWACC_CONTAINER) {
        ctx.waitUntil(coalesceEdgeRefresh(cacheKey, () => refreshMarketUpstream()));
      }

      const inm = normalizeEtagValue(request.headers.get("if-none-match"));
      if (etag && inm && inm === normalizeEtagValue(etag)) {
        return new Response(null, {
          status: 304,
          headers: {
            etag,
            "cache-control": cacheControl,
            "x-market-cache": isStale ? "STALE" : "HIT",
            "x-meowacc-schema": "meowacc.market/v1",
          },
        });
      }

      const hdrs = new Headers({
        "content-type": contentType ?? defaultContentType,
        "cache-control": cacheControl,
        "x-market-cache": isStale ? "STALE" : "HIT",
        "x-meowacc-schema": "meowacc.market/v1",
      });
      if (etag) hdrs.set("etag", etag);
      return new Response(body, { status: 200, headers: hdrs });
    }
  }

  if (!env.MEOWACC_CONTAINER) {
    return Response.json(
      { error: "backend_container_not_configured", path: url.pathname },
      { status: 503, headers: { "cache-control": "no-store" } }
    );
  }

  const tryServeLkg = async (cacheLabel = "STALE-FALLBACK"): Promise<Response | null> => {
    if (isHead || !env.MANIFEST_CACHE) return null;
    const rawLkg = await env.MANIFEST_CACHE.get(lkgKey).catch(() => null);
    if (!rawLkg) return null;
    const { body, etag, contentType } = parseCachedEnvelope(rawLkg, defaultContentType);
    if (!shouldCacheMarketEdgeBody(isBadge, body)) return null;
    const hdrs = new Headers({
      "content-type": contentType ?? defaultContentType,
      "cache-control": "no-store",
      "x-market-cache": cacheLabel,
      "x-meowacc-schema": "meowacc.market/v1",
    });
    if (etag) hdrs.set("etag", etag);
    return new Response(body, { status: 200, headers: hdrs });
  };

  const id = env.MEOWACC_CONTAINER.idFromName("primary");
  const stub = env.MEOWACC_CONTAINER.get(id);

  // If a valid LKG exists in KV and ctx.waitUntil is available, bound cold-boot latency
  // at SOFT_UPSTREAM_TIMEOUT_MS so even an epoch-rotated cold container never stalls for 30s.
  const canSoftFallback = !isHead && Boolean(env.MANIFEST_CACHE) && Boolean(ctx?.waitUntil);
  const fetchAndCache = async (): Promise<Response> => {
    const upstream = await stub.fetch(request);
    if (upstream.status === 200 && !isHead && env.MANIFEST_CACHE) {
      const body = await upstream.text();
      const etag = upstream.headers.get("etag");
      const contentType = upstream.headers.get("content-type") ?? defaultContentType;
      const cacheable = shouldCacheMarketEdgeBody(isBadge, body);
      if (cacheable) {
        const envelope: CachedMarketEnvelope = {
          body,
          etag,
          contentType,
          storedAtMs: Date.now(),
        };
        const serialized = JSON.stringify(envelope);
        await Promise.all([
          env.MANIFEST_CACHE.put(cacheKey, serialized, {
            expirationTtl: MARKET_KV_TTL_SECS,
          }).catch(() => {}),
          env.MANIFEST_CACHE.put(lkgKey, serialized, {
            expirationTtl: MARKET_KV_TTL_SECS,
          }).catch(() => {}),
        ]);
        const hdrs = new Headers(upstream.headers);
        hdrs.set("x-market-cache", "MISS");
        return new Response(body, { status: 200, headers: hdrs });
      }
      const lkgResp = await tryServeLkg("STALE-FALLBACK");
      if (lkgResp) return lkgResp;
      const hdrs = new Headers(upstream.headers);
      hdrs.set("x-market-cache", "BYPASS-EMPTY");
      hdrs.set("cache-control", "no-store");
      return new Response(body, { status: 200, headers: hdrs });
    }
    if (upstream.status >= 500) {
      const lkgResp = await tryServeLkg("STALE-FALLBACK");
      if (lkgResp) return lkgResp;
    }
    const hdrs = new Headers(upstream.headers);
    hdrs.set("x-market-cache", "BYPASS");
    return new Response(upstream.body, {
      status: upstream.status,
      statusText: upstream.statusText,
      headers: hdrs,
    });
  };

  if (canSoftFallback) {
    const work = fetchAndCache();
    const raced = await raceWithSoftTimeout(work, SOFT_UPSTREAM_TIMEOUT_MS);
    if (raced.timedOut) {
      const lkgResp = await tryServeLkg("STALE-TIMEOUT");
      if (lkgResp) {
        ctx!.waitUntil(work.catch(() => {}));
        return lkgResp;
      }
      // No LKG available yet: wait for the in-flight upstream request to finish
      try {
        return await work;
      } catch {
        return Response.json(
          { error: "backend_container_unavailable", path: url.pathname },
          { status: 503, headers: { "cache-control": "no-store" } }
        );
      }
    }
    return raced.value;
  }

  try {
    return await fetchAndCache();
  } catch {
    const lkgResp = await tryServeLkg("STALE-FALLBACK");
    if (lkgResp) return lkgResp;
    return Response.json(
      { error: "backend_container_unavailable", path: url.pathname },
      { status: 503, headers: { "cache-control": "no-store" } }
    );
  }
}

const CREDITWATCH_EPOCH_KEY = "creditwatch:v1:epoch";
const CREDITWATCH_KV_TTL_SECS = 86_400;
const CREDITWATCH_FRESH_MS = 20_000;
const CREDITWATCH_STATIC_FRESH_MS = 60_000;
let localCreditWatchEpochSeq = 0;

/**
 * O(1) atomic edge cache invalidation across every `/api/creditwatch/v1/*` GET route
 * (overview, providers, methodology, publications, comparative, surveillance, and SVG badges)
 * whenever a committee action, CreditWatch update, evidence filing, or telemetry ingest mutates state.
 */
async function purgeCreditWatchEdgeCache(kv?: KVNamespaceLike): Promise<void> {
  if (!kv) return;
  localCreditWatchEpochSeq += 1;
  const nextEpoch = `${Date.now()}-${localCreditWatchEpochSeq}`;
  await kv.put(CREDITWATCH_EPOCH_KEY, nextEpoch, { expirationTtl: 86_400 }).catch(() => {});
}

function shouldCacheCreditWatchEdgeBody(pathname: string, body: string): boolean {
  // Always allow static methodology spec and SVG badges to cache normally.
  if (
    pathname === "/api/creditwatch/v1/methodology" ||
    pathname.startsWith("/api/creditwatch/v1/badge/")
  ) {
    return true;
  }
  try {
    const parsed = JSON.parse(body) as {
      observed_turns_total?: number;
      observed_turns?: number;
      peers?: unknown[];
    };
    // Guard against cold-boot KV poisoning: never cache an unhydrated CreditWatch
    // overview or comparative report while the container has 0 observed turns.
    if (
      pathname === "/api/creditwatch/v1/overview" &&
      typeof parsed.observed_turns_total === "number" &&
      parsed.observed_turns_total === 0
    ) {
      return false;
    }
    if (
      pathname === "/api/creditwatch/v1/comparative" &&
      Array.isArray(parsed.peers) &&
      parsed.peers.length === 0
    ) {
      return false;
    }
  } catch {
    // Non-JSON body falls through safely
  }
  return true;
}

async function handleCreditWatchEdgeRequest(
  request: Request,
  url: URL,
  env: Env,
  ctx?: { waitUntil(promise: Promise<unknown>): void }
): Promise<Response> {
  const isHead = request.method === "HEAD";
  const epoch = env.MANIFEST_CACHE
    ? ((await env.MANIFEST_CACHE.get(CREDITWATCH_EPOCH_KEY).catch(() => null)) ?? "0")
    : "0";
  const cacheKey = `creditwatch:v1:e${epoch}:${url.pathname}${url.search}`;
  const lkgKey = `creditwatch:v1:lkg:${url.pathname}${url.search}`;
  const isBadge = url.pathname.startsWith("/api/creditwatch/v1/badge/");
  const isMethodology = url.pathname === "/api/creditwatch/v1/methodology";
  const defaultContentType = isBadge
    ? "image/svg+xml; charset=utf-8"
    : "application/json; charset=utf-8";
  const freshMs =
    isBadge || isMethodology ? CREDITWATCH_STATIC_FRESH_MS : CREDITWATCH_FRESH_MS;
  const cacheControl =
    isBadge || isMethodology
      ? "public, max-age=60, stale-while-revalidate=300"
      : "public, max-age=10, must-revalidate";

  const refreshCreditWatchUpstream = async (): Promise<Response | null> => {
    if (!env.MEOWACC_CONTAINER) return null;
    const id = env.MEOWACC_CONTAINER.idFromName("primary");
    const stub = env.MEOWACC_CONTAINER.get(id);
    const upstream = await stub.fetch(
      new Request(url.toString(), {
        method: "GET",
        headers: { accept: request.headers.get("accept") ?? "*/*" },
      })
    );
    if (upstream.status === 200 && env.MANIFEST_CACHE) {
      const body = await upstream.text();
      const etag = upstream.headers.get("etag");
      const contentType = upstream.headers.get("content-type") ?? defaultContentType;
      if (
        body.length > 0 &&
        body.length <= 2_000_000 &&
        shouldCacheCreditWatchEdgeBody(url.pathname, body)
      ) {
        const envelope: CachedMarketEnvelope = {
          body,
          etag,
          contentType,
          storedAtMs: Date.now(),
        };
        const serialized = JSON.stringify(envelope);
        await Promise.all([
          env.MANIFEST_CACHE.put(cacheKey, serialized, {
            expirationTtl: CREDITWATCH_KV_TTL_SECS,
          }).catch(() => {}),
          env.MANIFEST_CACHE.put(lkgKey, serialized, {
            expirationTtl: CREDITWATCH_KV_TTL_SECS,
          }).catch(() => {}),
        ]);
      }
      return new Response(body, { status: 200, headers: upstream.headers });
    }
    return upstream;
  };

  if (!isHead && env.MANIFEST_CACHE) {
    const rawCached = await env.MANIFEST_CACHE.get(cacheKey).catch(() => null);
    if (rawCached) {
      const { body, etag, contentType, storedAtMs } = parseCachedEnvelope(
        rawCached,
        defaultContentType
      );

      if (shouldCacheCreditWatchEdgeBody(url.pathname, body)) {
        const isStale =
          typeof storedAtMs === "number" && Date.now() - storedAtMs > freshMs;
        if (isStale && ctx && typeof ctx.waitUntil === "function" && env.MEOWACC_CONTAINER) {
          ctx.waitUntil(coalesceEdgeRefresh(cacheKey, () => refreshCreditWatchUpstream()));
        }

        const inm = normalizeEtagValue(request.headers.get("if-none-match"));
        if (etag && inm && inm === normalizeEtagValue(etag)) {
          return new Response(null, {
            status: 304,
            headers: {
              etag,
              "cache-control": cacheControl,
              "x-creditwatch-cache": isStale ? "STALE" : "HIT",
              "x-meowacc-schema": "meowacc.creditwatch/v1",
            },
          });
        }

        const hdrs = new Headers({
          "content-type": contentType ?? defaultContentType,
          "cache-control": cacheControl,
          "x-creditwatch-cache": isStale ? "STALE" : "HIT",
          "x-meowacc-schema": "meowacc.creditwatch/v1",
        });
        if (etag) hdrs.set("etag", etag);
        return new Response(body, { status: 200, headers: hdrs });
      }
    }
  }

  if (!env.MEOWACC_CONTAINER) {
    return Response.json(
      { error: "backend_container_not_configured", path: url.pathname },
      { status: 503, headers: { "cache-control": "no-store" } }
    );
  }

  const tryServeLkg = async (cacheLabel = "STALE-FALLBACK"): Promise<Response | null> => {
    if (isHead || !env.MANIFEST_CACHE) return null;
    const rawLkg = await env.MANIFEST_CACHE.get(lkgKey).catch(() => null);
    if (!rawLkg) return null;
    const { body, etag, contentType } = parseCachedEnvelope(rawLkg, defaultContentType);
    if (!shouldCacheCreditWatchEdgeBody(url.pathname, body)) return null;
    const hdrs = new Headers({
      "content-type": contentType ?? defaultContentType,
      "cache-control": "no-store",
      "x-creditwatch-cache": cacheLabel,
      "x-meowacc-schema": "meowacc.creditwatch/v1",
    });
    if (etag) hdrs.set("etag", etag);
    return new Response(body, { status: 200, headers: hdrs });
  };

  const id = env.MEOWACC_CONTAINER.idFromName("primary");
  const stub = env.MEOWACC_CONTAINER.get(id);
  const canSoftFallback = !isHead && Boolean(env.MANIFEST_CACHE) && Boolean(ctx?.waitUntil);

  const fetchAndCache = async (): Promise<Response> => {
    const upstream = await stub.fetch(request);
    if (upstream.status === 200 && !isHead && env.MANIFEST_CACHE) {
      const body = await upstream.text();
      const etag = upstream.headers.get("etag");
      const contentType = upstream.headers.get("content-type") ?? defaultContentType;
      const cacheable =
        body.length > 0 &&
        body.length <= 2_000_000 &&
        shouldCacheCreditWatchEdgeBody(url.pathname, body);
      if (cacheable) {
        const envelope: CachedMarketEnvelope = {
          body,
          etag,
          contentType,
          storedAtMs: Date.now(),
        };
        const serialized = JSON.stringify(envelope);
        await Promise.all([
          env.MANIFEST_CACHE.put(cacheKey, serialized, {
            expirationTtl: CREDITWATCH_KV_TTL_SECS,
          }).catch(() => {}),
          env.MANIFEST_CACHE.put(lkgKey, serialized, {
            expirationTtl: CREDITWATCH_KV_TTL_SECS,
          }).catch(() => {}),
        ]);
        const hdrs = new Headers(upstream.headers);
        hdrs.set("x-creditwatch-cache", "MISS");
        return new Response(body, { status: 200, headers: hdrs });
      }
      const lkgResp = await tryServeLkg("STALE-FALLBACK");
      if (lkgResp) return lkgResp;
      const hdrs = new Headers(upstream.headers);
      hdrs.set("x-creditwatch-cache", "BYPASS-EMPTY");
      hdrs.set("cache-control", "no-store");
      return new Response(body, { status: 200, headers: hdrs });
    }
    if (upstream.status >= 500) {
      const lkgResp = await tryServeLkg("STALE-FALLBACK");
      if (lkgResp) return lkgResp;
    }
    const hdrs = new Headers(upstream.headers);
    hdrs.set("x-creditwatch-cache", "BYPASS");
    return new Response(upstream.body, {
      status: upstream.status,
      statusText: upstream.statusText,
      headers: hdrs,
    });
  };

  if (canSoftFallback) {
    const work = fetchAndCache();
    const raced = await raceWithSoftTimeout(work, SOFT_UPSTREAM_TIMEOUT_MS);
    if (raced.timedOut) {
      const lkgResp = await tryServeLkg("STALE-TIMEOUT");
      if (lkgResp) {
        ctx!.waitUntil(work.catch(() => {}));
        return lkgResp;
      }
      try {
        return await work;
      } catch {
        return Response.json(
          { error: "backend_container_unavailable", path: url.pathname },
          { status: 503, headers: { "cache-control": "no-store" } }
        );
      }
    }
    return raced.value;
  }

  try {
    return await fetchAndCache();
  } catch {
    const lkgResp = await tryServeLkg("STALE-FALLBACK");
    if (lkgResp) return lkgResp;
    return Response.json(
      { error: "backend_container_unavailable", path: url.pathname },
      { status: 503, headers: { "cache-control": "no-store" } }
    );
  }
}

const CHESS_EPOCH_KEY = "chess:v1:epoch";
let localChessEpochSeq = 0;

/**
 * O(1) atomic edge cache invalidation across public `/api/chess/v1/leaderboard` and
 * `/api/chess/v1/overview` whenever any match move, resignation, draw, or queue action mutates state.
 */
async function purgeChessEdgeCache(kv?: KVNamespaceLike): Promise<void> {
  if (!kv) return;
  localChessEpochSeq += 1;
  const nextEpoch = `${Date.now()}-${localChessEpochSeq}`;
  await kv.put(CHESS_EPOCH_KEY, nextEpoch, { expirationTtl: 86_400 }).catch(() => {});
}

async function handleChessEdgeRequest(
  request: Request,
  url: URL,
  env: Env
): Promise<Response> {
  const isHead = request.method === "HEAD";
  const epoch = env.MANIFEST_CACHE
    ? ((await env.MANIFEST_CACHE.get(CHESS_EPOCH_KEY).catch(() => null)) ?? "0")
    : "0";
  const cacheKey = `chess:v1:e${epoch}:${url.pathname}${url.search}`;
  const cacheControl = "public, max-age=5, must-revalidate";

  if (!isHead && env.MANIFEST_CACHE) {
    const rawCached = await env.MANIFEST_CACHE.get(cacheKey).catch(() => null);
    if (rawCached) {
      let body = rawCached;
      let etag: string | null = null;
      try {
        const parsed = JSON.parse(rawCached) as Partial<CachedMarketEnvelope>;
        if (typeof parsed.body === "string") {
          body = parsed.body;
          etag = parsed.etag ?? null;
        }
      } catch {
        // Legacy raw string cache entry
      }

      const inm = normalizeEtagValue(request.headers.get("if-none-match"));
      if (etag && inm && inm === normalizeEtagValue(etag)) {
        return new Response(null, {
          status: 304,
          headers: {
            etag,
            "cache-control": cacheControl,
            "x-chess-cache": "HIT",
            "x-meowacc-schema": "meowacc.chess/v1",
          },
        });
      }

      const hdrs = new Headers({
        "content-type": "application/json; charset=utf-8",
        "cache-control": cacheControl,
        "x-chess-cache": "HIT",
        "x-meowacc-schema": "meowacc.chess/v1",
      });
      if (etag) hdrs.set("etag", etag);
      return new Response(body, { status: 200, headers: hdrs });
    }
  }

  if (!env.MEOWACC_CONTAINER) {
    return Response.json(
      { error: "backend_container_not_configured", path: url.pathname },
      { status: 503, headers: { "cache-control": "no-store" } }
    );
  }

  const id = env.MEOWACC_CONTAINER.idFromName("primary");
  const stub = env.MEOWACC_CONTAINER.get(id);
  const upstream = await stub.fetch(request);
  if (upstream.status === 200 && !isHead && env.MANIFEST_CACHE) {
    const body = await upstream.text();
    const etag = upstream.headers.get("etag");
    if (body.length > 0 && body.length <= 1_000_000) {
      const envelope: CachedMarketEnvelope = {
        body,
        etag,
        contentType: "application/json; charset=utf-8",
      };
      await env.MANIFEST_CACHE.put(cacheKey, JSON.stringify(envelope), {
        expirationTtl: 10,
      }).catch(() => {});
    }
    const hdrs = new Headers(upstream.headers);
    hdrs.set("x-chess-cache", "MISS");
    return new Response(body, { status: 200, headers: hdrs });
  }
  const hdrs = new Headers(upstream.headers);
  hdrs.set("x-chess-cache", "BYPASS");
  return new Response(upstream.body, {
    status: upstream.status,
    statusText: upstream.statusText,
    headers: hdrs,
  });
}
