// [LAYER: UI]
// Pure Web-standard GLXB v1/v2 sharded binary JSONB decoder & FNV-1a shard router.
// Wire-compatible 1:1 with `dreambees-alpha`, `HEAV3NS-MICRO`, and `MEOWACC` Rust codecs.

const GLXB_MAGIC = [0x47, 0x4c, 0x58, 0x42] as const; // "GLXB"
const ENCODING_RAW = 0;
const ENCODING_ZLIB = 1;
const ENCODING_ZLIB_BALANCED = 2;
const GLXB_V3_HEADER_LEN = 40;
const FLAG_KEY_INTERNED = 0x01;
const MAX_DECOMPRESSED_BYTES = 16 * 1024 * 1024; // 16 MiB browser bomb guard

const TAG_NULL = 0;
const TAG_FALSE = 1;
const TAG_TRUE = 2;
const TAG_I64 = 3;
const TAG_U64 = 4;
const TAG_F64 = 5;
const TAG_STR = 6;
const TAG_ARRAY = 7;
const TAG_OBJECT = 8;
const TAG_STR_REF = 9;

export interface GlxbDecodedShard<T> {
  version: number;
  encoding: number;
  compressed: boolean;
  compressedBytes: number;
  rawBytes: number;
  compressionRatio: number;
  keyInterned?: boolean;
  minTimestampMs?: number;
  maxTimestampMs?: number;
  records: T[];
}

function readVaruint(buf: Uint8Array, state: { pos: number }): number {
  let result = 0n;
  let shift = 0n;
  for (;;) {
    if (state.pos >= buf.byteLength) throw new Error('GLXB_VARINT_EOF');
    const b = buf[state.pos++];
    result |= BigInt(b & 0x7f) << shift;
    if ((b & 0x80) === 0) return Number(result);
    shift += 7n;
    if (shift >= 64n) throw new Error('GLXB_VARINT_OVERFLOW');
  }
}

function zigzagDecode(v: number): number {
  const b = BigInt(v);
  return Number((b >> 1n) ^ -(b & 1n));
}

function decodeInternedValue(
  buf: Uint8Array,
  state: { pos: number },
  keys: string[],
  decoder: TextDecoder,
  depth: number,
): unknown {
  if (depth > 32) throw new Error('GLXB_DEPTH_EXCEEDED');
  if (state.pos >= buf.byteLength) throw new Error('GLXB_TAG_EOF');
  const tag = buf[state.pos++];
  switch (tag) {
    case TAG_NULL:
      return null;
    case TAG_FALSE:
      return false;
    case TAG_TRUE:
      return true;
    case TAG_I64:
      return zigzagDecode(readVaruint(buf, state));
    case TAG_U64:
      return readVaruint(buf, state);
    case TAG_F64: {
      if (state.pos + 8 > buf.byteLength) throw new Error('GLXB_F64_EOF');
      const dv = new DataView(buf.buffer, buf.byteOffset + state.pos, 8);
      state.pos += 8;
      return dv.getFloat64(0, true);
    }
    case TAG_STR: {
      const len = readVaruint(buf, state);
      if (state.pos + len > buf.byteLength) throw new Error('GLXB_STR_EOF');
      const s = decoder.decode(buf.subarray(state.pos, state.pos + len));
      state.pos += len;
      return s;
    }
    case TAG_STR_REF: {
      const sid = readVaruint(buf, state);
      if (sid >= keys.length) throw new Error(`GLXB_STR_REF_OOB:${sid}`);
      return keys[sid];
    }
    case TAG_ARRAY: {
      const len = readVaruint(buf, state);
      const arr: unknown[] = [];
      for (let i = 0; i < len; i += 1) {
        arr.push(decodeInternedValue(buf, state, keys, decoder, depth + 1));
      }
      return arr;
    }
    case TAG_OBJECT: {
      const len = readVaruint(buf, state);
      const obj: Record<string, unknown> = {};
      for (let i = 0; i < len; i += 1) {
        const kid = readVaruint(buf, state);
        if (kid >= keys.length) throw new Error(`GLXB_KEY_REF_OOB:${kid}`);
        obj[keys[kid]] = decodeInternedValue(buf, state, keys, decoder, depth + 1);
      }
      return obj;
    }
    default:
      throw new Error(`GLXB_UNKNOWN_TAG:${tag}`);
  }
}

function decodeInternedRecordsBody<T>(body: Uint8Array): T[] {
  const state = { pos: 0 };
  const decoder = new TextDecoder('utf-8');
  const keyCount = readVaruint(body, state);
  const keys: string[] = [];
  for (let i = 0; i < keyCount; i += 1) {
    const len = readVaruint(body, state);
    if (state.pos + len > body.byteLength) throw new Error('GLXB_KEY_EOF');
    keys.push(decoder.decode(body.subarray(state.pos, state.pos + len)));
    state.pos += len;
  }
  const recordCount = readVaruint(body, state);
  const out: T[] = [];
  for (let i = 0; i < recordCount; i += 1) {
    out.push(decodeInternedValue(body, state, keys, decoder, 0) as T);
  }
  return out;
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

  if (version === 3) {
    if (bytes.byteLength < GLXB_V3_HEADER_LEN) {
      throw new Error('GLXB_V3_HEADER_TOO_SHORT');
    }
    const encoding = bytes[6];
    const flags = bytes[7];
    const rawLen = view.getUint32(12, true);
    const payloadLen = view.getUint32(16, true);
    const minTimestampMs = Number(view.getBigUint64(20, true));
    const maxTimestampMs = Number(view.getBigUint64(28, true));
    const payload = bytes.subarray(GLXB_V3_HEADER_LEN);
    if (payload.byteLength !== payloadLen) {
      throw new Error(
        `GLXB_V3_PAYLOAD_LEN_MISMATCH: expected ${payloadLen}, got ${payload.byteLength}`,
      );
    }

    let rawBody: Uint8Array;
    if (encoding === ENCODING_RAW) {
      rawBody = payload;
    } else if (encoding === ENCODING_ZLIB || encoding === ENCODING_ZLIB_BALANCED) {
      rawBody = await inflateZlibChecked(payload, rawLen);
    } else {
      throw new Error(`GLXB_UNSUPPORTED_ENCODING: ${encoding}`);
    }

    const keyInterned = (flags & FLAG_KEY_INTERNED) !== 0;
    const records = keyInterned
      ? decodeInternedRecordsBody<T>(rawBody)
      : decodeRecordsBody<T>(rawBody);
    return {
      version,
      encoding,
      compressed: encoding !== ENCODING_RAW,
      compressedBytes: bytes.byteLength,
      rawBytes: rawLen,
      compressionRatio: bytes.byteLength > 0 ? rawLen / bytes.byteLength : 1,
      keyInterned,
      minTimestampMs,
      maxTimestampMs,
      records,
    };
  }

  throw new Error(`GLXB_UNSUPPORTED_VERSION: ${version}`);
}
