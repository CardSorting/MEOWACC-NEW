// [LAYER: UI]
// Pure Web-standard GLXB v1/v2 sharded binary JSONB decoder & FNV-1a shard router.
// Wire-compatible 1:1 with `dreambees-alpha`, `HEAV3NS-MICRO`, and `MEOWACC` Rust codecs.

const GLXB_MAGIC = [0x47, 0x4c, 0x58, 0x42] as const; // "GLXB"
const ENCODING_RAW = 0;
const ENCODING_ZLIB = 1;
const ENCODING_ZLIB_BALANCED = 2;
const MAX_DECOMPRESSED_BYTES = 16 * 1024 * 1024; // 16 MiB browser bomb guard

export interface GlxbDecodedShard<T> {
  version: number;
  encoding: number;
  compressed: boolean;
  compressedBytes: number;
  rawBytes: number;
  compressionRatio: number;
  records: T[];
}

/** Deterministic 64-bit FNV-1a shard assignment matching Rust `shard_index_for_id` verbatim. */
export function fnv1aShardIndex(id: string, numShards: number): number {
  const shards = BigInt(Math.max(1, numShards));
  const bytes = new TextEncoder().encode(id);
  let hash = 0xcbf29ce484222325n;
  const prime = 0x100000001b3n;
  const mask64 = 0xffffffffffffffffn;
  for (let i = 0; i < bytes.length; i += 1) {
    hash ^= BigInt(bytes[i]);
    hash = (hash * prime) & mask64;
  }
  return Number(hash % shards);
}

/** Computes lowercase hex SHA-256 when SubtleCrypto is available (secure contexts / Node 20+). */
export async function sha256HexBytes(bytes: Uint8Array): Promise<string | null> {
  const subtle = globalThis.crypto?.subtle;
  if (!subtle) return null;
  const copy = new Uint8Array(bytes.byteLength);
  copy.set(bytes);
  const digest = await subtle.digest('SHA-256', copy.buffer);
  const arr = new Uint8Array(digest);
  let hex = '';
  for (let i = 0; i < arr.length; i += 1) {
    hex += arr[i].toString(16).padStart(2, '0');
  }
  return hex;
}

/** Decompresses an RFC-1950 zlib payload via Web standard `DecompressionStream('deflate')`. */
async function inflateZlibChecked(
  payload: Uint8Array,
  expectedRawLen: number,
): Promise<Uint8Array> {
  if (expectedRawLen > MAX_DECOMPRESSED_BYTES) {
    throw new Error(
      `GLXB_BUDGET_EXCEEDED: expectedRawLen (${expectedRawLen}) > ${MAX_DECOMPRESSED_BYTES}`,
    );
  }
  if (typeof DecompressionStream === 'undefined') {
    throw new Error('GLXB_DECOMPRESS_UNAVAILABLE: DecompressionStream is not supported');
  }
  const ds = new DecompressionStream('deflate');
  const writer = ds.writable.getWriter();
  const copy = new Uint8Array(payload.byteLength);
  copy.set(payload);
  const writePromise = writer.write(copy).then(() => writer.close());

  const reader = ds.readable.getReader();
  const chunks: Uint8Array[] = [];
  let total = 0;
  for (;;) {
    const { value, done } = await reader.read();
    if (done) break;
    if (value) {
      total += value.byteLength;
      if (total > expectedRawLen) {
        throw new Error('GLXB_ZLIB_LENGTH_EXCEEDED: decompressed payload exceeds header raw_len');
      }
      chunks.push(value);
    }
  }
  await writePromise;

  if (total !== expectedRawLen) {
    throw new Error(`GLXB_ZLIB_TRUNCATED: decoded ${total}B != expected ${expectedRawLen}B`);
  }
  const out = new Uint8Array(total);
  let offset = 0;
  for (const chunk of chunks) {
    out.set(chunk, offset);
    offset += chunk.byteLength;
  }
  return out;
}

function decodeRecordsBody<T>(body: Uint8Array): T[] {
  if (body.byteLength < 4) {
    throw new Error('GLXB_TRUNCATED_BODY: missing record count');
  }
  const view = new DataView(body.buffer, body.byteOffset, body.byteLength);
  const count = view.getUint32(0, true);
  const decoder = new TextDecoder('utf-8');
  const out: T[] = [];
  let pos = 4;

  for (let idx = 0; idx < count; idx += 1) {
    if (pos + 4 > body.byteLength) {
      throw new Error(`GLXB_TRUNCATED_RECORD_LEN at index ${idx}`);
    }
    const len = view.getUint32(pos, true);
    pos += 4;
    if (pos + len > body.byteLength) {
      throw new Error(`GLXB_TRUNCATED_RECORD_PAYLOAD at index ${idx}`);
    }
    const jsonStr = decoder.decode(body.subarray(pos, pos + len));
    out.push(JSON.parse(jsonStr) as T);
    pos += len;
  }
  return out;
}

/**
 * Decodes a `GLXB` v1 (raw) or `GLXB` v2 (winner-take-all zlib) binary JSONB shard,
 * optionally verifying its expected SHA-256 digest before decompression.
 */
export async function decodeGlxbShard<T>(
  bytes: Uint8Array,
  expectedSha256?: string,
): Promise<GlxbDecodedShard<T>> {
  if (bytes.byteLength < 10) {
    throw new Error('GLXB_HEADER_TOO_SHORT');
  }
  for (let i = 0; i < 4; i += 1) {
    if (bytes[i] !== GLXB_MAGIC[i]) {
      throw new Error('GLXB_INVALID_MAGIC');
    }
  }

  if (expectedSha256) {
    const actual = await sha256HexBytes(bytes);
    if (actual && actual !== expectedSha256.toLowerCase()) {
      throw new Error(`GLXB_SHA256_MISMATCH: expected ${expectedSha256}, got ${actual}`);
    }
  }

  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const version = view.getUint16(4, true);

  if (version === 1) {
    const body = bytes.subarray(6);
    const records = decodeRecordsBody<T>(body);
    return {
      version,
      encoding: ENCODING_RAW,
      compressed: false,
      compressedBytes: bytes.byteLength,
      rawBytes: body.byteLength,
      compressionRatio: 1,
      records,
    };
  }

  if (version === 2) {
    if (bytes.byteLength < 11) {
      throw new Error('GLXB_V2_HEADER_TOO_SHORT');
    }
    const encoding = bytes[6];
    const rawLen = view.getUint32(7, true);
    const payload = bytes.subarray(11);
    let rawBody: Uint8Array;

    if (encoding === ENCODING_RAW) {
      if (payload.byteLength !== rawLen) {
        throw new Error(
          `GLXB_RAW_LEN_MISMATCH: expected ${rawLen}, got ${payload.byteLength}`,
        );
      }
      rawBody = payload;
    } else if (encoding === ENCODING_ZLIB || encoding === ENCODING_ZLIB_BALANCED) {
      rawBody = await inflateZlibChecked(payload, rawLen);
    } else {
      throw new Error(`GLXB_UNSUPPORTED_ENCODING: ${encoding}`);
    }

    const records = decodeRecordsBody<T>(rawBody);
    return {
      version,
      encoding,
      compressed: encoding !== ENCODING_RAW,
      compressedBytes: bytes.byteLength,
      rawBytes: rawLen,
      compressionRatio: bytes.byteLength > 0 ? rawLen / bytes.byteLength : 1,
      records,
    };
  }

  throw new Error(`GLXB_UNSUPPORTED_VERSION: ${version}`);
}
