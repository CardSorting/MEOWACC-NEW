// [LAYER: INFRASTRUCTURE]
// Private backend & admin-only R2 bucket handler for Lightweight CUA Session VODs
// (`/api/admin/cua-vod/*`). Strictly isolated from frontend/ASSETS:
// - Rejects all browser CORS preflights (`OPTIONS`) and `Origin:` headers with `403`.
// - Requires constant-time `MEOWACC_INTERNAL_SECRET` (>= 16 non-placeholder chars).
// - Enforces lightweight CUA VOD ceiling (`64 MiB` max video, `4 MiB` max chunk, `4 MiB` max timeline).
// - Uses R2 Native Multipart Upload when available for O(1) Worker RAM assembly, with bounded
//   streaming SHA-256 and fail-closed ISO BMFF MP4 (standard & fragmented fMP4) / WebM validation.
// - Serves authenticated RFC 7233 HTTP Range streaming (`206 Partial Content`) and cron TTL sweeps.

import { createHash } from "node:crypto";

export interface CuaVodR2ObjectBody {
  readonly key: string;
  readonly size: number;
  readonly uploaded?: Date | string;
  readonly customMetadata?: Record<string, string>;
  readonly httpMetadata?: { contentType?: string };
  readonly body?: ReadableStream<Uint8Array> | null;
  arrayBuffer(): Promise<ArrayBuffer>;
}

export interface CuaVodR2UploadedPart {
  readonly partNumber: number;
  readonly etag: string;
}

export interface CuaVodR2MultipartUpload {
  readonly uploadId: string;
  uploadPart(partNumber: number, value: ArrayBuffer | Uint8Array): Promise<CuaVodR2UploadedPart>;
  complete(uploadedParts: CuaVodR2UploadedPart[]): Promise<unknown>;
  abort(): Promise<void>;
}

export interface CuaVodR2BucketLike {
  get(
    key: string,
    options?: { range?: { offset: number; length: number } }
  ): Promise<CuaVodR2ObjectBody | null>;
  head?(key: string): Promise<{ size: number; httpMetadata?: { contentType?: string }; customMetadata?: Record<string, string> } | null>;
  put(
    key: string,
    value: ArrayBuffer | Uint8Array | string,
    options?: {
      httpMetadata?: { contentType?: string };
      customMetadata?: Record<string, string>;
    }
  ): Promise<unknown>;
  list(options?: {
    prefix?: string;
    limit?: number;
    include?: Array<"httpMetadata" | "customMetadata">;
  }): Promise<{
    objects: Array<{
      key: string;
      size: number;
      uploaded?: Date | string;
      customMetadata?: Record<string, string>;
    }>;
    truncated?: boolean;
  }>;
  delete(key: string): Promise<void>;
  createMultipartUpload?(
    key: string,
    options?: { httpMetadata?: { contentType?: string }; customMetadata?: Record<string, string> }
  ): Promise<CuaVodR2MultipartUpload>;
}

export interface CuaVodEnv {
  CUA_VOD_BUCKET?: CuaVodR2BucketLike;
  MEOWACC_CONTAINER?: {
    idFromName(name: string): unknown;
    get(id: unknown): { fetch(input: Request | string, init?: RequestInit): Promise<Response> };
  };
  MEOWACC_INTERNAL_SECRET?: string;
}

export const ADMIN_CUA_VOD_PREFIX = "/api/admin/cua-vod";
export const CUA_VOD_BUCKET_NAME = "meowacc-cua-vods";
export const MAX_CUA_VOD_BYTES = 64 * 1024 * 1024;
export const DEFAULT_CUA_VOD_PART_BYTES = 1024 * 1024;
export const MAX_CUA_VOD_PART_BYTES = 4 * 1024 * 1024;
/** Cloudflare R2 S3-compatible minimum byte size for every non-final multipart upload part (5 MiB). */
export const R2_MIN_MULTIPART_PART_BYTES = 5 * 1024 * 1024;
export const MAX_CUA_VOD_TIMELINE_BYTES = 4 * 1024 * 1024;
export const MAX_CUA_VOD_STREAM_CHUNK_BYTES = 4 * 1024 * 1024;
export const MAX_CUA_VOD_PARTS = 256;
const STALE_STAGING_TTL_MS = 4 * 60 * 60 * 1000;
const MIN_ADMIN_SECRET_LEN = 16;

const META_PREFIX = "cua-vods/meta/";
const MEDIA_PREFIX = "cua-vods/media/";
const TIMELINE_PREFIX = "cua-vods/timelines/";
const STAGING_PREFIX = "cua-vods/staging/";

const PRIVATE_ADMIN_HEADERS: Record<string, string> = {
  "cache-control": "no-store, private",
  "x-robots-tag": "noindex, nofollow",
  "x-meowacc-scope": "admin-backend-only",
  "x-content-type-options": "nosniff",
  "referrer-policy": "no-referrer",
};

export interface CuaVodManifest {
  schemaVersion: number;
  sessionId: string;
  scopeKey: string;
  status: "recording_pending" | "uploading" | "available" | "failed" | "expired";
  containerFormat: "video/mp4" | "video/webm";
  captureSource: string;
  fps: number;
  width: number;
  height: number;
  partSizeBytes?: number;
  createdAtMs: number;
  updatedAtMs: number;
  retentionDays: number;
  expiresAtMs: number;
  sizeBytes: number | null;
  sha256: string | null;
  durationMs: number | null;
  timelineBytes: number | null;
  timelineSha256: string | null;
  timelineEventCount: number | null;
  diagnosticsSummary: Record<string, unknown> | null;
  failureReason: string | null;
}

function adminJson(payload: unknown, status: number): Response {
  return Response.json(payload, { status, headers: { ...PRIVATE_ADMIN_HEADERS } });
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

async function constantTimeEqual(a: string, b: string): Promise<boolean> {
  const enc = new TextEncoder();
  const [da, db] = await Promise.all([sha256Bytes(enc.encode(a)), sha256Bytes(enc.encode(b))]);
  let diff = da.length ^ db.length;
  for (let i = 0; i < da.length; i += 1) diff |= da[i] ^ db[i];
  return diff === 0;
}

function isPlaceholderSecret(secret: string): boolean {
  const lower = secret.toLowerCase();
  return (
    lower.includes("replace-with") ||
    lower.includes("changeme") ||
    secret === "0".repeat(secret.length)
  );
}

export function validateCuaVodSessionId(raw: string): string | null {
  const s = raw.trim();
  if (s.length < 4 || s.length > 96) return null;
  if (!/^[a-zA-Z0-9][a-zA-Z0-9._-]*$/.test(s)) return null;
  if (s.includes("..")) return null;
  return s;
}

export function validateCuaVodContainerFormat(raw: string): "video/mp4" | "video/webm" | null {
  const mime = raw.split(";")[0].trim().toLowerCase();
  if (mime === "video/mp4" || mime === "video/webm") return mime;
  return null;
}

function mediaExt(format: "video/mp4" | "video/webm"): "mp4" | "webm" {
  return format === "video/webm" ? "webm" : "mp4";
}

function metaKey(id: string): string {
  return `${META_PREFIX}${id}.json`;
}

function mediaKey(id: string, format: "video/mp4" | "video/webm"): string {
  return `${MEDIA_PREFIX}${id}.${mediaExt(format)}`;
}

function timelineKey(id: string): string {
  return `${TIMELINE_PREFIX}${id}.jsonl`;
}

function stagingPrefix(id: string): string {
  return `${STAGING_PREFIX}${id}/`;
}

function stagingPartKey(id: string, partNumber: number): string {
  return `${stagingPrefix(id)}part_${String(partNumber).padStart(6, "0")}.bin`;
}

export function validateCuaVodContainerBytes(
  contentType: "video/mp4" | "video/webm",
  bytes: Uint8Array
): string | null {
  if (bytes.byteLength < 32) {
    return "CUA VOD payload too short (< 32 bytes) to be a valid media container";
  }
  if (bytes.byteLength > MAX_CUA_VOD_BYTES) {
    return `CUA VOD payload exceeds lightweight ceiling (${MAX_CUA_VOD_BYTES} bytes)`;
  }
  if (contentType === "video/webm") {
    if (bytes[0] !== 0x1a || bytes[1] !== 0x45 || bytes[2] !== 0xdf || bytes[3] !== 0xa3) {
      return "invalid WebM container: missing EBML magic header";
    }
    const win = bytes.subarray(0, Math.min(bytes.byteLength, 4096));
    let hasWebm = false;
    let hasSeg = false;
    for (let i = 0; i + 4 <= win.byteLength; i += 1) {
      if (win[i] === 0x77 && win[i + 1] === 0x65 && win[i + 2] === 0x62 && win[i + 3] === 0x6d) {
        hasWebm = true;
      }
      if (win[i] === 0x18 && win[i + 1] === 0x53 && win[i + 2] === 0x80 && win[i + 3] === 0x67) {
        hasSeg = true;
      }
    }
    if (!hasWebm || !hasSeg) {
      return "invalid WebM container: missing 'webm' DocType or Segment element";
    }
    return null;
  }

  // ISO BMFF MP4 validator supporting BOTH standard MP4 (ftyp+moov+mdat) AND
  // crash-safe fragmented fMP4 (ftyp+moov+moof).
  const dv = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  let pos = 0;
  let sawFtyp = false;
  let sawMoov = false;
  let sawMediaPayload = false;
  let boxes = 0;
  while (pos + 8 <= bytes.byteLength && boxes < 8192) {
    const size32 = dv.getUint32(pos, false);
    const boxType = String.fromCharCode(
      bytes[pos + 4],
      bytes[pos + 5],
      bytes[pos + 6],
      bytes[pos + 7]
    );
    let boxSize = size32;
    let hdr = 8;
    if (size32 === 1) {
      if (pos + 16 > bytes.byteLength) return "truncated 64-bit MP4 box header";
      const big = dv.getBigUint64(pos + 8, false);
      if (big > BigInt(MAX_CUA_VOD_BYTES)) return "MP4 64-bit box size exceeds ceiling";
      boxSize = Number(big);
      hdr = 16;
    } else if (size32 === 0) {
      boxSize = bytes.byteLength - pos;
    }
    if (boxSize < hdr || pos + boxSize > bytes.byteLength) {
      return `corrupt or truncated MP4 box '${boxType}' at offset ${pos}`;
    }
    if (pos === 0 && boxType !== "ftyp") {
      return "invalid MP4 container: missing leading 'ftyp' box";
    }
    if (boxType === "ftyp") sawFtyp = true;
    else if (boxType === "moov") {
      if (boxSize <= hdr) return "corrupt MP4 container: empty 'moov' box";
      sawMoov = true;
    } else if (boxType === "mdat" || boxType === "moof") {
      sawMediaPayload = true;
    }
    pos += boxSize;
    boxes += 1;
  }
  if (!sawFtyp || !sawMoov || !sawMediaPayload || pos !== bytes.byteLength) {
    return `incomplete MP4/fMP4 container (ftyp=${sawFtyp}, moov=${sawMoov}, payload=${sawMediaPayload}, parsed=${pos}/${bytes.byteLength})`;
  }
  return null;
}

function containsRawSecretPattern(body: Uint8Array): boolean {
  const sample = new TextDecoder("utf-8", { fatal: false }).decode(body);
  const openAiPrefix = ["sk", "-proj-"].join("");
  const anthropicPrefix = ["sk", "-ant-"].join("");
  const pemMarker = ["-----BEGIN ", "PRIVATE KEY-----"].join("");
  if (
    sample.includes(openAiPrefix) ||
    sample.includes(anthropicPrefix) ||
    sample.includes(pemMarker)
  ) {
    return true;
  }
  if (/\bAKIA[0-9A-Z]{16}\b/.test(sample)) return true;
  if (/\bgh[pousr]_[A-Za-z0-9]{24,}\b/.test(sample)) return true;
  return false;
}

function parseRangeHeader(
  rangeHeader: string,
  total: number
): { start: number; end: number } | null {
  const m = /^bytes=(\d*)-(\d*)$/i.exec(rangeHeader.trim());
  if (!m || total <= 0) return null;
  const [, startStr, endStr] = m;
  if (!startStr && !endStr) return null;
  if (!startStr) {
    const suffix = Number(endStr);
    if (!Number.isFinite(suffix) || suffix <= 0) return null;
    const start = Math.max(0, total - Math.min(suffix, MAX_CUA_VOD_STREAM_CHUNK_BYTES));
    return { start, end: total - 1 };
  }
  const start = Number(startStr);
  if (!Number.isFinite(start) || start < 0 || start >= total) return null;
  if (!endStr) {
    return { start, end: Math.min(total - 1, start + MAX_CUA_VOD_STREAM_CHUNK_BYTES - 1) };
  }
  const end = Number(endStr);
  if (!Number.isFinite(end) || end < start) return null;
  return {
    start,
    end: Math.min(total - 1, end, start + MAX_CUA_VOD_STREAM_CHUNK_BYTES - 1),
  };
}

async function loadManifest(bucket: CuaVodR2BucketLike, id: string): Promise<CuaVodManifest | null> {
  const obj = await bucket.get(metaKey(id));
  if (!obj) return null;
  try {
    const raw = new TextDecoder().decode(await obj.arrayBuffer());
    return JSON.parse(raw) as CuaVodManifest;
  } catch {
    return null;
  }
}

async function saveManifest(bucket: CuaVodR2BucketLike, manifest: CuaVodManifest): Promise<void> {
  await bucket.put(metaKey(manifest.sessionId), JSON.stringify(manifest), {
    httpMetadata: { contentType: "application/json" },
    customMetadata: {
      sessionId: manifest.sessionId,
      status: manifest.status,
      expiresAtMs: String(manifest.expiresAtMs),
    },
  });
}

interface StagedPartMeta {
  num: number;
  key: string;
  size: number;
  offset: number;
}

async function listStagingParts(
  bucket: CuaVodR2BucketLike,
  id: string
): Promise<{ partNumbers: number[]; keys: string[]; parts: StagedPartMeta[]; totalSize: number }> {
  const listed = await bucket.list({ prefix: stagingPrefix(id), limit: MAX_CUA_VOD_PARTS + 8 });
  const items: Array<{ num: number; key: string; size: number }> = [];
  for (const obj of listed.objects) {
    const m = /part_(\d+)\.bin$/.exec(obj.key);
    if (m) items.push({ num: Number(m[1]), key: obj.key, size: obj.size });
  }
  items.sort((a, b) => a.num - b.num);
  let offset = 0;
  const parts: StagedPartMeta[] = items.map((i) => {
    const entry = { ...i, offset };
    offset += i.size;
    return entry;
  });
  return {
    partNumbers: items.map((i) => i.num),
    keys: items.map((i) => i.key),
    parts,
    totalSize: offset,
  };
}

/// Reads an arbitrary small byte window `[start, start + len)` across staged R2 parts in O(1) RAM
/// (never assembling the entire 64 MiB file into Cloudflare Worker isolate memory).
async function readStagedSlice(
  bucket: CuaVodR2BucketLike,
  parts: StagedPartMeta[],
  start: number,
  len: number
): Promise<Uint8Array | null> {
  const out = new Uint8Array(len);
  let written = 0;
  let cursor = start;
  while (written < len) {
    const part = parts.find((p) => cursor >= p.offset && cursor < p.offset + p.size);
    if (!part) return null;
    const localOffset = cursor - part.offset;
    const take = Math.min(len - written, part.size - localOffset);
    const obj = await bucket.get(part.key, { range: { offset: localOffset, length: take } });
    if (!obj) return null;
    const buf = new Uint8Array(await obj.arrayBuffer());
    const slice = buf.byteLength > take ? buf.subarray(localOffset, localOffset + take) : buf;
    if (slice.byteLength < take) return null;
    out.set(slice.subarray(0, take), written);
    written += take;
    cursor += take;
  }
  return out;
}

/// O(1)-RAM streaming ISO BMFF MP4/fMP4 & WebM validator directly over staged R2 parts.
async function validateStagedCuaVodContainer(
  bucket: CuaVodR2BucketLike,
  parts: StagedPartMeta[],
  contentType: "video/mp4" | "video/webm",
  totalSize: number
): Promise<string | null> {
  if (totalSize < 32) {
    return "CUA VOD payload too short (< 32 bytes) to be a valid media container";
  }
  if (totalSize > MAX_CUA_VOD_BYTES) {
    return `CUA VOD payload exceeds lightweight ceiling (${MAX_CUA_VOD_BYTES} bytes)`;
  }
  if (contentType === "video/webm") {
    const head = await readStagedSlice(bucket, parts, 0, Math.min(totalSize, 4096));
    if (!head) return "failed to read staged WebM header";
    return validateCuaVodContainerBytes("video/webm", head);
  }
  let pos = 0;
  let sawFtyp = false;
  let sawMoov = false;
  let sawPayload = false;
  let boxes = 0;
  while (pos + 8 <= totalSize && boxes < 8192) {
    const hdr = await readStagedSlice(bucket, parts, pos, 8);
    if (!hdr) return `failed to read MP4 box header at offset ${pos}`;
    const dv = new DataView(hdr.buffer, hdr.byteOffset, hdr.byteLength);
    const size32 = dv.getUint32(0, false);
    const boxType = String.fromCharCode(hdr[4], hdr[5], hdr[6], hdr[7]);
    let boxSize = size32;
    let hdrLen = 8;
    if (size32 === 1) {
      if (pos + 16 > totalSize) return "truncated 64-bit MP4 box header";
      const ext = await readStagedSlice(bucket, parts, pos + 8, 8);
      if (!ext) return "failed to read 64-bit MP4 box size";
      const big = new DataView(ext.buffer, ext.byteOffset, ext.byteLength).getBigUint64(0, false);
      if (big > BigInt(MAX_CUA_VOD_BYTES)) return "MP4 64-bit box size exceeds ceiling";
      boxSize = Number(big);
      hdrLen = 16;
    } else if (size32 === 0) {
      boxSize = totalSize - pos;
    }
    if (boxSize < hdrLen || pos + boxSize > totalSize) {
      return `corrupt or truncated MP4 box '${boxType}' at offset ${pos}`;
    }
    if (pos === 0 && boxType !== "ftyp") {
      return "invalid MP4 container: missing leading 'ftyp' box";
    }
    if (boxType === "ftyp") sawFtyp = true;
    else if (boxType === "moov") {
      if (boxSize <= hdrLen) return "corrupt MP4 container: empty 'moov' box";
      sawMoov = true;
    } else if (boxType === "mdat" || boxType === "moof") {
      sawPayload = true;
    }
    pos += boxSize;
    boxes += 1;
  }
  if (!sawFtyp || !sawMoov || !sawPayload || pos !== totalSize) {
    return `incomplete MP4/fMP4 container (ftyp=${sawFtyp}, moov=${sawMoov}, payload=${sawPayload}, parsed=${pos}/${totalSize})`;
  }
  return null;
}

async function deleteStagingParts(bucket: CuaVodR2BucketLike, id: string): Promise<void> {
  const { keys } = await listStagingParts(bucket, id);
  if (keys.length > 0) {
    await Promise.all(keys.map((k) => bucket.delete(k)));
  }
}

export async function sweepExpiredCuaVodsEdge(env: CuaVodEnv): Promise<{
  swept: boolean;
  expiredSessions: number;
  cleanedStagingParts: number;
}> {
  const bucket = env.CUA_VOD_BUCKET;
  if (!bucket) return { swept: false, expiredSessions: 0, cleanedStagingParts: 0 };
  const now = Date.now();
  const listed = await bucket.list({ prefix: META_PREFIX, limit: 250, include: ["customMetadata"] });
  let expiredSessions = 0;
  let cleanedStagingParts = 0;

  for (const obj of listed.objects) {
    const id = obj.key.slice(META_PREFIX.length).replace(/\.json$/, "");
    const manifest = await loadManifest(bucket, id);
    if (!manifest) continue;
    const isExpired = now >= manifest.expiresAtMs;
    const isStaleUpload =
      (manifest.status === "recording_pending" || manifest.status === "uploading") &&
      now - manifest.updatedAtMs >= STALE_STAGING_TTL_MS;
    if (isExpired) {
      await bucket.delete(mediaKey(id, manifest.containerFormat)).catch(() => {});
      await bucket.delete(timelineKey(id)).catch(() => {});
      const staged = await listStagingParts(bucket, id);
      cleanedStagingParts += staged.keys.length;
      await deleteStagingParts(bucket, id);
      manifest.status = "expired";
      manifest.updatedAtMs = now;
      await saveManifest(bucket, manifest);
      expiredSessions += 1;
    } else if (isStaleUpload) {
      const staged = await listStagingParts(bucket, id);
      cleanedStagingParts += staged.keys.length;
      await deleteStagingParts(bucket, id);
      manifest.status = "failed";
      manifest.failureReason = "stale_upload_expired";
      manifest.updatedAtMs = now;
      await saveManifest(bucket, manifest);
    }
  }
  return { swept: true, expiredSessions, cleanedStagingParts };
}

export async function handleAdminCuaVodRequest(
  request: Request,
  url: URL,
  env: CuaVodEnv
): Promise<Response> {
  // Backend & admin only: explicitly reject browser CORS preflight & Origin headers.
  if (request.method === "OPTIONS" || request.headers.has("origin")) {
    return adminJson(
      {
        error: "forbidden_browser_origin",
        message: "CUA VOD bucket endpoints are private backend/admin-only and never exposed to browsers.",
      },
      403
    );
  }

  const configuredSecret = (env.MEOWACC_INTERNAL_SECRET ?? "").trim();
  if (configuredSecret.length < MIN_ADMIN_SECRET_LEN || isPlaceholderSecret(configuredSecret)) {
    return adminJson(
      {
        error: "admin_secret_not_configured",
        message: "MEOWACC_INTERNAL_SECRET (>= 16 chars) must be configured for CUA VOD bucket access.",
      },
      503
    );
  }

  const providedSecret = (request.headers.get("x-meowacc-internal-secret") ?? "").trim();
  if (!providedSecret || !(await constantTimeEqual(configuredSecret, providedSecret))) {
    return adminJson(
      { error: "unauthorized_admin_only", message: "Valid x-meowacc-internal-secret required." },
      401
    );
  }

  const bucket = env.CUA_VOD_BUCKET;
  if (!bucket) {
    if (env.MEOWACC_CONTAINER) {
      const id = env.MEOWACC_CONTAINER.idFromName("primary");
      const stub = env.MEOWACC_CONTAINER.get(id);
      const upstream = await stub.fetch(request);
      const hdrs = new Headers(upstream.headers);
      for (const [k, v] of Object.entries(PRIVATE_ADMIN_HEADERS)) hdrs.set(k, v);
      return new Response(upstream.body, {
        status: upstream.status,
        statusText: upstream.statusText,
        headers: hdrs,
      });
    }
    return adminJson({ error: "cua_vod_bucket_not_configured" }, 503);
  }

  const subPath = url.pathname.slice(ADMIN_CUA_VOD_PREFIX.length);
  const segs = subPath.split("/").filter(Boolean);

  if (segs.length === 1 && segs[0] === "sweep" && request.method === "POST") {
    const summary = await sweepExpiredCuaVodsEdge(env);
    return adminJson({ bucket: CUA_VOD_BUCKET_NAME, ...summary }, 200);
  }

  if (segs.length === 1 && segs[0] === "sessions") {
    if (request.method === "POST") return handleCreateSession(request, bucket);
    if (request.method === "GET") return handleListSessions(url, bucket);
    return adminJson({ error: "method_not_allowed" }, 405);
  }

  if (segs.length >= 2 && segs[0] === "sessions") {
    const sessionId = validateCuaVodSessionId(decodeURIComponent(segs[1]));
    if (!sessionId) return adminJson({ error: "invalid_session_id" }, 400);

    if (segs.length === 2) {
      if (request.method === "GET") return handleGetSession(sessionId, bucket);
      if (request.method === "DELETE") return handleDeleteSession(sessionId, bucket);
      return adminJson({ error: "method_not_allowed" }, 405);
    }

    if (segs.length === 3 && segs[2] === "parts" && request.method === "GET") {
      const manifest = await loadManifest(bucket, sessionId);
      if (!manifest) return adminJson({ error: "session_not_found" }, 404);
      const { partNumbers, totalSize } = await listStagingParts(bucket, sessionId);
      return adminJson(
        { sessionId, status: manifest.status, uploadedParts: partNumbers, stagedBytes: totalSize },
        200
      );
    }

    if (segs.length === 4 && segs[2] === "parts" && request.method === "PUT") {
      const partNumber = Number.parseInt(segs[3], 10);
      return handleUploadPart(request, bucket, sessionId, partNumber);
    }

    if (segs.length === 3 && segs[2] === "complete" && request.method === "POST") {
      return handleCompleteSession(request, bucket, sessionId);
    }

    if (segs.length === 3 && segs[2] === "timeline") {
      if (request.method === "POST") return handleUploadTimeline(request, bucket, sessionId);
      if (request.method === "GET") return handleGetTimeline(bucket, sessionId);
      return adminJson({ error: "method_not_allowed" }, 405);
    }

    if (segs.length === 3 && segs[2] === "stream") {
      if (request.method === "GET" || request.method === "HEAD") {
        return handleStreamVideo(request, bucket, sessionId);
      }
      return adminJson({ error: "method_not_allowed" }, 405);
    }
  }

  return adminJson({ error: "route_not_found" }, 404);
}

async function handleCreateSession(
  request: Request,
  bucket: CuaVodR2BucketLike
): Promise<Response> {
  let body: Record<string, unknown>;
  try {
    body = (await request.json()) as Record<string, unknown>;
  } catch {
    return adminJson({ error: "invalid_json" }, 400);
  }
  const sessionId = validateCuaVodSessionId(String(body.sessionId ?? body.session_id ?? ""));
  if (!sessionId) return adminJson({ error: "invalid_session_id" }, 400);

  const containerFormat = validateCuaVodContainerFormat(
    String(body.containerFormat ?? body.container_format ?? "video/mp4")
  );
  if (!containerFormat) {
    return adminJson({ error: "unsupported_container_format", allowed: ["video/mp4", "video/webm"] }, 400);
  }

  const existing = await loadManifest(bucket, sessionId);
  if (existing && existing.status === "available") {
    return adminJson(
      {
        bucket: CUA_VOD_BUCKET_NAME,
        session: existing,
        uploadedParts: [],
        partSizeBytes: existing.partSizeBytes ?? DEFAULT_CUA_VOD_PART_BYTES,
        maxSizeBytes: MAX_CUA_VOD_BYTES,
        alreadyAvailable: true,
      },
      200
    );
  }

  const now = Date.now();
  const retentionRaw = Number(body.retentionDays ?? body.retention_days ?? 30);
  const retentionDays = Number.isFinite(retentionRaw)
    ? Math.max(1, Math.min(90, Math.round(retentionRaw)))
    : 30;
  const fpsRaw = Number(body.fps ?? 2);
  const widthRaw = Number(body.width ?? 1280);
  const heightRaw = Number(body.height ?? 800);
  const partSizeRaw = Number(body.partSizeBytes ?? body.part_size_bytes ?? DEFAULT_CUA_VOD_PART_BYTES);
  const negotiatedPartSize = Number.isFinite(partSizeRaw)
    ? Math.max(64 * 1024, Math.min(MAX_CUA_VOD_PART_BYTES, Math.round(partSizeRaw)))
    : DEFAULT_CUA_VOD_PART_BYTES;

  const manifest: CuaVodManifest = existing ?? {
    schemaVersion: 1,
    sessionId,
    scopeKey: String(body.scopeKey ?? body.scope_key ?? "workspace:global").slice(0, 128),
    status: "recording_pending",
    containerFormat,
    captureSource: String(body.captureSource ?? body.capture_source ?? "heav3ns_cua_lightweight").slice(0, 64),
    fps: Number.isFinite(fpsRaw) ? Math.max(1, Math.min(15, Math.round(fpsRaw))) : 2,
    width: Number.isFinite(widthRaw) ? Math.max(160, Math.min(3840, Math.round(widthRaw))) : 1280,
    height: Number.isFinite(heightRaw) ? Math.max(120, Math.min(2160, Math.round(heightRaw))) : 800,
    partSizeBytes: negotiatedPartSize,
    createdAtMs: now,
    updatedAtMs: now,
    retentionDays,
    expiresAtMs: now + retentionDays * 86_400_000,
    sizeBytes: null,
    sha256: null,
    durationMs: null,
    timelineBytes: null,
    timelineSha256: null,
    timelineEventCount: null,
    diagnosticsSummary: null,
    failureReason: null,
  };
  manifest.updatedAtMs = now;
  await saveManifest(bucket, manifest);
  const { partNumbers } = await listStagingParts(bucket, sessionId);
  return adminJson(
    {
      bucket: CUA_VOD_BUCKET_NAME,
      session: manifest,
      uploadedParts: partNumbers,
      partSizeBytes: manifest.partSizeBytes ?? DEFAULT_CUA_VOD_PART_BYTES,
      maxSizeBytes: MAX_CUA_VOD_BYTES,
      alreadyAvailable: false,
    },
    existing ? 200 : 201
  );
}

async function handleUploadPart(
  request: Request,
  bucket: CuaVodR2BucketLike,
  sessionId: string,
  partNumber: number
): Promise<Response> {
  if (!Number.isInteger(partNumber) || partNumber < 1 || partNumber > MAX_CUA_VOD_PARTS) {
    return adminJson({ error: "invalid_part_number", range: `1..=${MAX_CUA_VOD_PARTS}` }, 400);
  }
  const manifest = await loadManifest(bucket, sessionId);
  if (!manifest) return adminJson({ error: "session_not_found" }, 404);
  if (manifest.status === "available") {
    return adminJson({ error: "session_already_completed" }, 409);
  }

  const declaredLen = Number.parseInt(request.headers.get("content-length") ?? "0", 10);
  if (Number.isFinite(declaredLen) && declaredLen > MAX_CUA_VOD_PART_BYTES) {
    return adminJson({ error: "part_too_large", maxPartBytes: MAX_CUA_VOD_PART_BYTES }, 413);
  }

  const bytes = new Uint8Array(await request.arrayBuffer());
  if (bytes.byteLength === 0 || bytes.byteLength > MAX_CUA_VOD_PART_BYTES) {
    return adminJson(
      { error: "invalid_part_size", maxPartBytes: MAX_CUA_VOD_PART_BYTES },
      bytes.byteLength > MAX_CUA_VOD_PART_BYTES ? 413 : 400
    );
  }

  const actualSha = bytesToHex(await sha256Bytes(bytes));
  const declaredSha = (request.headers.get("x-heav3ns-part-sha256") ?? "").trim().toLowerCase();
  if (declaredSha) {
    if (!/^[0-9a-f]{64}$/.test(declaredSha) || !(await constantTimeEqual(declaredSha, actualSha))) {
      return adminJson({ error: "part_sha256_mismatch", expected: declaredSha, actual: actualSha }, 400);
    }
  }

  const prior = await listStagingParts(bucket, sessionId);
  if (prior.totalSize + bytes.byteLength > MAX_CUA_VOD_BYTES) {
    return adminJson({ error: "session_size_ceiling_exceeded", maxBytes: MAX_CUA_VOD_BYTES }, 413);
  }

  await bucket.put(stagingPartKey(sessionId, partNumber), bytes, {
    httpMetadata: { contentType: "application/octet-stream" },
    customMetadata: { sessionId, partNumber: String(partNumber), sha256: actualSha },
  });
  manifest.status = "uploading";
  manifest.updatedAtMs = Date.now();
  await saveManifest(bucket, manifest);

  const after = await listStagingParts(bucket, sessionId);
  return adminJson(
    {
      sessionId,
      partNumber,
      partBytes: bytes.byteLength,
      partSha256: actualSha,
      uploadedParts: after.partNumbers,
    },
    200
  );
}

async function handleCompleteSession(
  request: Request,
  bucket: CuaVodR2BucketLike,
  sessionId: string
): Promise<Response> {
  let body: Record<string, unknown>;
  try {
    body = (await request.json()) as Record<string, unknown>;
  } catch {
    return adminJson({ error: "invalid_json" }, 400);
  }
  const manifest = await loadManifest(bucket, sessionId);
  if (!manifest) return adminJson({ error: "session_not_found" }, 404);

  const expectedSize = Number(body.expectedSizeBytes ?? body.expected_size_bytes);
  const expectedSha = String(body.expectedSha256 ?? body.expected_sha256 ?? "")
    .trim()
    .toLowerCase();
  if (!Number.isInteger(expectedSize) || expectedSize < 32 || expectedSize > MAX_CUA_VOD_BYTES) {
    return adminJson({ error: "invalid_expected_size_bytes" }, 400);
  }
  if (!/^[0-9a-f]{64}$/.test(expectedSha)) {
    return adminJson({ error: "invalid_expected_sha256" }, 400);
  }

  if (manifest.status === "available") {
    if (manifest.sha256 === expectedSha && manifest.sizeBytes === expectedSize) {
      return adminJson(
        { bucket: CUA_VOD_BUCKET_NAME, session: manifest, deduplicated: true },
        200
      );
    }
    return adminJson({ error: "session_already_completed_with_different_digest" }, 409);
  }

  const { partNumbers, keys, parts, totalSize: preflightSize } = await listStagingParts(bucket, sessionId);
  if (keys.length === 0) {
    return adminJson({ error: "zero_parts_uploaded" }, 400);
  }
  for (let i = 0; i < partNumbers.length; i += 1) {
    if (partNumbers[i] !== i + 1) {
      return adminJson(
        { error: "missing_contiguous_part", missingPart: i + 1, foundPart: partNumbers[i] },
        400
      );
    }
  }
  if (preflightSize > MAX_CUA_VOD_BYTES) {
    await deleteStagingParts(bucket, sessionId);
    return adminJson({ error: "session_size_ceiling_exceeded" }, 413);
  }
  if (preflightSize !== expectedSize) {
    await deleteStagingParts(bucket, sessionId);
    return adminJson(
      { error: "size_mismatch", assembled: preflightSize, expected: expectedSize },
      400
    );
  }

  // O(1)-RAM streaming container validation over staged parts BEFORE touching final object!
  const containerErr = await validateStagedCuaVodContainer(
    bucket,
    parts,
    manifest.containerFormat,
    expectedSize
  );
  if (containerErr) {
    await deleteStagingParts(bucket, sessionId);
    manifest.status = "failed";
    manifest.failureReason = containerErr;
    manifest.updatedAtMs = Date.now();
    await saveManifest(bucket, manifest);
    return adminJson({ error: "invalid_media_container", message: containerErr }, 400);
  }

  const targetKey = mediaKey(sessionId, manifest.containerFormat);
  const putOpts = {
    httpMetadata: { contentType: manifest.containerFormat },
    customMetadata: {
      sessionId,
      sha256: expectedSha,
      sizeBytes: String(expectedSize),
    },
  };

  // O(1)-RAM streaming SHA-256 + native R2 Multipart Upload coalesced to exact 5 MiB non-final
  // R2 parts (R2_MIN_MULTIPART_PART_BYTES) so tiny 512 KiB/1 MiB client chunks comply with live
  // Cloudflare R2 multipart rules while keeping Worker RAM <= 5 MiB + 1 staged chunk!
  let actualSha: string;
  if (typeof bucket.createMultipartUpload === "function" && parts.length > 1) {
    const hasher = createHash("sha256");
    const mpu = await bucket.createMultipartUpload(targetKey, putOpts);
    try {
      const uploadedParts: CuaVodR2UploadedPart[] = [];
      const accum = new Uint8Array(Math.min(expectedSize, R2_MIN_MULTIPART_PART_BYTES));
      let accumLen = 0;
      let r2PartNum = 1;
      let totalRead = 0;
      for (let i = 0; i < parts.length; i += 1) {
        const obj = await bucket.get(parts[i].key);
        if (!obj) {
          await mpu.abort().catch(() => {});
          await deleteStagingParts(bucket, sessionId);
          return adminJson({ error: "staged_part_missing", key: parts[i].key }, 400);
        }
        const buf = new Uint8Array(await obj.arrayBuffer());
        totalRead += buf.byteLength;
        hasher.update(buf);
        let pos = 0;
        while (pos < buf.byteLength) {
          const take = Math.min(buf.byteLength - pos, accum.byteLength - accumLen);
          accum.set(buf.subarray(pos, pos + take), accumLen);
          accumLen += take;
          pos += take;
          if (accumLen === accum.byteLength) {
            uploadedParts.push(await mpu.uploadPart(r2PartNum, accum.subarray(0, accumLen)));
            r2PartNum += 1;
            accumLen = 0;
          }
        }
      }
      if (accumLen > 0) {
        uploadedParts.push(await mpu.uploadPart(r2PartNum, accum.subarray(0, accumLen)));
      }
      if (totalRead !== expectedSize) {
        await mpu.abort().catch(() => {});
        await deleteStagingParts(bucket, sessionId);
        return adminJson({ error: "size_mismatch", assembled: totalRead, expected: expectedSize }, 400);
      }
      actualSha = hasher.digest("hex");
      if (!(await constantTimeEqual(expectedSha, actualSha))) {
        await mpu.abort().catch(() => {});
        await deleteStagingParts(bucket, sessionId);
        return adminJson({ error: "sha256_mismatch", expected: expectedSha, actual: actualSha }, 400);
      }
      await mpu.complete(uploadedParts);
    } catch (err) {
      await mpu.abort().catch(() => {});
      throw err;
    }
  } else {
    const assembled = new Uint8Array(expectedSize);
    let offset = 0;
    for (const part of parts) {
      const obj = await bucket.get(part.key);
      if (!obj) {
        await deleteStagingParts(bucket, sessionId);
        return adminJson({ error: "staged_part_missing", key: part.key }, 400);
      }
      const buf = new Uint8Array(await obj.arrayBuffer());
      if (offset + buf.byteLength > expectedSize) {
        await deleteStagingParts(bucket, sessionId);
        return adminJson(
          { error: "size_mismatch", assembled: offset + buf.byteLength, expected: expectedSize },
          400
        );
      }
      assembled.set(buf, offset);
      offset += buf.byteLength;
    }
    if (offset !== expectedSize) {
      await deleteStagingParts(bucket, sessionId);
      return adminJson({ error: "size_mismatch", assembled: offset, expected: expectedSize }, 400);
    }
    actualSha = bytesToHex(await sha256Bytes(assembled));
    if (!(await constantTimeEqual(expectedSha, actualSha))) {
      await deleteStagingParts(bucket, sessionId);
      return adminJson({ error: "sha256_mismatch", expected: expectedSha, actual: actualSha }, 400);
    }
    await bucket.put(targetKey, assembled, putOpts);
  }

  await deleteStagingParts(bucket, sessionId);

  const durationMs = Number(body.durationMs ?? body.duration_ms);
  manifest.status = "available";
  manifest.sizeBytes = expectedSize;
  manifest.sha256 = actualSha;
  manifest.durationMs = Number.isFinite(durationMs) && durationMs >= 0 ? Math.round(durationMs) : null;
  manifest.failureReason = null;
  manifest.updatedAtMs = Date.now();
  await saveManifest(bucket, manifest);

  return adminJson(
    { bucket: CUA_VOD_BUCKET_NAME, session: manifest, deduplicated: false },
    201
  );
}

async function gunzipBounded(compressed: Uint8Array, maxBytes: number): Promise<Uint8Array | null> {
  const ds = new DecompressionStream("gzip");
  const writer = ds.writable.getWriter();
  const writePromise = writer.write(compressed).then(() => writer.close());
  const reader = ds.readable.getReader();
  const chunks: Uint8Array[] = [];
  let total = 0;
  try {
    while (true) {
      const { value, done } = await reader.read();
      if (done) break;
      if (value) {
        total += value.byteLength;
        if (total > maxBytes) {
          await reader.cancel().catch(() => {});
          return null;
        }
        chunks.push(value);
      }
    }
    await writePromise;
  } catch {
    return null;
  }
  const out = new Uint8Array(total);
  let off = 0;
  for (const c of chunks) {
    out.set(c, off);
    off += c.byteLength;
  }
  return out;
}

async function handleUploadTimeline(
  request: Request,
  bucket: CuaVodR2BucketLike,
  sessionId: string
): Promise<Response> {
  const manifest = await loadManifest(bucket, sessionId);
  if (!manifest) return adminJson({ error: "session_not_found" }, 404);

  const wireBytes = new Uint8Array(await request.arrayBuffer());
  if (wireBytes.byteLength === 0 || wireBytes.byteLength > MAX_CUA_VOD_TIMELINE_BYTES) {
    return adminJson(
      { error: "invalid_timeline_size", maxBytes: MAX_CUA_VOD_TIMELINE_BYTES },
      wireBytes.byteLength > MAX_CUA_VOD_TIMELINE_BYTES ? 413 : 400
    );
  }
  const expectedSha = (request.headers.get("x-heav3ns-payload-sha256") ?? "").trim().toLowerCase();
  if (!/^[0-9a-f]{64}$/.test(expectedSha)) {
    return adminJson({ error: "missing_or_invalid_sha256" }, 400);
  }
  const wireSha = bytesToHex(await sha256Bytes(wireBytes));
  if (!(await constantTimeEqual(expectedSha, wireSha))) {
    return adminJson({ error: "sha256_mismatch", expected: expectedSha, actual: wireSha }, 400);
  }

  const contentEncoding = (request.headers.get("content-encoding") ?? "").trim().toLowerCase();
  let bytes: Uint8Array;
  if (contentEncoding === "gzip") {
    const inflated = await gunzipBounded(wireBytes, MAX_CUA_VOD_TIMELINE_BYTES);
    if (!inflated || inflated.byteLength === 0) {
      return adminJson(
        { error: "invalid_or_oversized_gzip_timeline", maxBytes: MAX_CUA_VOD_TIMELINE_BYTES },
        413
      );
    }
    bytes = inflated;
  } else if (contentEncoding && contentEncoding !== "identity") {
    return adminJson({ error: "unsupported_content_encoding" }, 415);
  } else {
    bytes = wireBytes;
  }

  if (containsRawSecretPattern(bytes)) {
    return adminJson(
      { error: "unredacted_secret_rejected", message: "Timeline rejected by edge secret guard." },
      422
    );
  }

  const text = new TextDecoder("utf-8", { fatal: false }).decode(bytes);
  const lines = text
    .split("\n")
    .map((l) => l.trim())
    .filter(Boolean);
  let diagnosticsSummary: Record<string, unknown> | null = null;
  for (const line of lines) {
    try {
      const parsed = JSON.parse(line) as Record<string, unknown>;
      if (parsed.kind === "diagnostics_summary" && typeof parsed.summary === "object" && parsed.summary) {
        diagnosticsSummary = parsed.summary as Record<string, unknown>;
      }
    } catch {
      return adminJson({ error: "invalid_timeline_jsonl" }, 400);
    }
  }

  const storedSha = contentEncoding === "gzip" ? bytesToHex(await sha256Bytes(bytes)) : wireSha;
  await bucket.put(timelineKey(sessionId), bytes, {
    httpMetadata: { contentType: "application/x-ndjson" },
    customMetadata: {
      sessionId,
      sha256: storedSha,
      wireBytes: String(wireBytes.byteLength),
      eventCount: String(lines.length),
    },
  });

  manifest.timelineBytes = bytes.byteLength;
  manifest.timelineSha256 = storedSha;
  manifest.timelineEventCount = lines.length;
  if (diagnosticsSummary) manifest.diagnosticsSummary = diagnosticsSummary;
  manifest.updatedAtMs = Date.now();
  await saveManifest(bucket, manifest);

  return adminJson(
    {
      bucket: CUA_VOD_BUCKET_NAME,
      sessionId,
      timelineSha256: storedSha,
      wireBytes: wireBytes.byteLength,
      timelineBytes: bytes.byteLength,
      compressed: contentEncoding === "gzip",
      eventCount: lines.length,
    },
    201
  );
}

async function handleGetTimeline(
  bucket: CuaVodR2BucketLike,
  sessionId: string
): Promise<Response> {
  const manifest = await loadManifest(bucket, sessionId);
  if (manifest && (manifest.status === "expired" || Date.now() >= manifest.expiresAtMs)) {
    return adminJson({ error: "vod_expired" }, 410);
  }
  const obj = await bucket.get(timelineKey(sessionId));
  if (!obj) return adminJson({ error: "timeline_not_found" }, 404);
  const bytes = await obj.arrayBuffer();
  const hdrs = new Headers(PRIVATE_ADMIN_HEADERS);
  hdrs.set("content-type", "application/x-ndjson");
  if (obj.customMetadata?.sha256) hdrs.set("x-heav3ns-payload-sha256", obj.customMetadata.sha256);
  return new Response(bytes, { status: 200, headers: hdrs });
}

async function handleListSessions(url: URL, bucket: CuaVodR2BucketLike): Promise<Response> {
  const limitRaw = Number.parseInt(url.searchParams.get("limit") ?? "50", 10);
  const limit = Number.isFinite(limitRaw) ? Math.max(1, Math.min(limitRaw, 200)) : 50;
  const statusFilter = (url.searchParams.get("status") ?? "").trim().toLowerCase();
  // Avoid over-reading R2 metadata objects when no status filter is active.
  const listCap = statusFilter ? 200 : limit;
  const listed = await bucket.list({ prefix: META_PREFIX, limit: listCap });
  const sessions: CuaVodManifest[] = [];
  let totalBytes = 0;

  for (const obj of listed.objects) {
    const id = obj.key.slice(META_PREFIX.length).replace(/\.json$/, "");
    const m = await loadManifest(bucket, id);
    if (!m) continue;
    if (statusFilter && m.status !== statusFilter) continue;
    totalBytes += (m.sizeBytes ?? 0) + (m.timelineBytes ?? 0);
    sessions.push(m);
    if (sessions.length >= limit) break;
  }
  sessions.sort((a, b) => b.createdAtMs - a.createdAtMs);

  return adminJson(
    {
      bucket: CUA_VOD_BUCKET_NAME,
      scope: "admin-backend-only",
      totalSessions: sessions.length,
      totalBytes,
      sessions,
    },
    200
  );
}

async function handleGetSession(sessionId: string, bucket: CuaVodR2BucketLike): Promise<Response> {
  const manifest = await loadManifest(bucket, sessionId);
  if (!manifest) return adminJson({ error: "session_not_found" }, 404);
  return adminJson({ bucket: CUA_VOD_BUCKET_NAME, session: manifest }, 200);
}

async function handleDeleteSession(
  sessionId: string,
  bucket: CuaVodR2BucketLike
): Promise<Response> {
  const manifest = await loadManifest(bucket, sessionId);
  await deleteStagingParts(bucket, sessionId);
  if (manifest) {
    await bucket.delete(mediaKey(sessionId, manifest.containerFormat)).catch(() => {});
  } else {
    await bucket.delete(mediaKey(sessionId, "video/mp4")).catch(() => {});
    await bucket.delete(mediaKey(sessionId, "video/webm")).catch(() => {});
  }
  await bucket.delete(timelineKey(sessionId)).catch(() => {});
  await bucket.delete(metaKey(sessionId)).catch(() => {});
  return adminJson({ deleted: Boolean(manifest), sessionId }, 200);
}

async function handleStreamVideo(
  request: Request,
  bucket: CuaVodR2BucketLike,
  sessionId: string
): Promise<Response> {
  const manifest = await loadManifest(bucket, sessionId);
  if (!manifest) {
    return adminJson({ error: "vod_not_available" }, 404);
  }
  if (manifest.status === "expired" || Date.now() >= manifest.expiresAtMs) {
    return adminJson({ error: "vod_expired" }, 410);
  }
  if (manifest.status !== "available" || !manifest.sizeBytes) {
    return adminJson({ error: "vod_not_available" }, 404);
  }
  const key = mediaKey(sessionId, manifest.containerFormat);
  const total = manifest.sizeBytes;
  const hdrs = new Headers(PRIVATE_ADMIN_HEADERS);
  hdrs.set("content-type", manifest.containerFormat);
  hdrs.set("accept-ranges", "bytes");
  if (manifest.sha256) hdrs.set("x-heav3ns-payload-sha256", manifest.sha256);

  if (request.method === "HEAD") {
    hdrs.set("content-length", String(total));
    return new Response(null, { status: 200, headers: hdrs });
  }

  const rangeHdr = request.headers.get("range");
  if (rangeHdr) {
    const parsed = parseRangeHeader(rangeHdr, total);
    if (!parsed) {
      hdrs.set("content-range", `bytes */${total}`);
      return new Response(null, { status: 416, headers: hdrs });
    }
    const length = parsed.end - parsed.start + 1;
    const obj = await bucket.get(key, { range: { offset: parsed.start, length } });
    if (!obj) return adminJson({ error: "vod_media_missing" }, 404);
    const body = obj.body ?? (await obj.arrayBuffer()).slice(0, length);
    hdrs.set("content-length", String(length));
    hdrs.set("content-range", `bytes ${parsed.start}-${parsed.end}/${total}`);
    return new Response(body, { status: 206, headers: hdrs });
  }

  const obj = await bucket.get(key);
  if (!obj) return adminJson({ error: "vod_media_missing" }, 404);
  const body = obj.body ?? (await obj.arrayBuffer());
  hdrs.set("content-length", String(total));
  return new Response(body, { status: 200, headers: hdrs });
}
