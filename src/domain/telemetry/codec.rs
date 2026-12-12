// [LAYER: DOMAIN]
//! Sharded binary JSONB (`GLXB` v1 raw / v2 winner-take-all zlib / v3 Zenith self-verifying,
//! key-interned, time-indexed shard) codec and deterministic composite sharding.
//!
//! Backward compatibility:
//! - Decodes `GLXB` v1 & v2 verbatim from `dreambees-alpha`.
//! - Encodes `GLXB` v3 with:
//!   * Fixed 40-byte header exposing `[min_timestamp_ms, max_timestamp_ms]` and `record_count`
//!     for O(1) header-only shard pruning (zero decompression on out-of-window shards).
//!   * Lossless structural JSON key-dictionary interning + compact varint value stream before
//!     adaptive zlib compression (2x-4x denser than raw JSON+zlib on structured telemetry).
//!   * Standalone IEEE CRC32 integrity verification over header + payload.
//!   * Decompression bomb budget & ratio enforcement before allocation.

use std::collections::HashMap;

use chrono::{TimeZone, Utc};
use serde::{de::DeserializeOwned, Serialize};
use serde_json::{Map, Number, Value};

use crate::domain::errors::StudioError;
use crate::plumbing::{
    compress_adaptive, compress_winner_take_all, decompress_checked_with_budget,
    CompressionProfile, Crc32Hasher, DecompressionBudget, ENCODING_RAW,
};

pub const JSONB_MAGIC: &[u8; 4] = b"GLXB";
pub const JSONB_VERSION_V1: u16 = 1;
pub const JSONB_VERSION_V2: u16 = 2;
pub const JSONB_VERSION_V3: u16 = 3;
pub const GLXB_V3_HEADER_LEN: usize = 40;
pub const FLAG_KEY_INTERNED: u8 = 0x01;
pub const FLAG_STR_INTERNED: u8 = 0x02;

const MAX_NESTING_DEPTH: usize = 32;
const MAX_KEY_COUNT: usize = 32_768;
const MAX_CONTAINER_LEN: usize = 1_000_000;
const MAX_INTERNED_VALUE_STR_LEN: usize = 64;

const TAG_NULL: u8 = 0;
const TAG_FALSE: u8 = 1;
const TAG_TRUE: u8 = 2;
const TAG_I64: u8 = 3;
const TAG_U64: u8 = 4;
const TAG_F64: u8 = 5;
const TAG_STR: u8 = 6;
const TAG_ARRAY: u8 = 7;
const TAG_OBJECT: u8 = 8;
const TAG_STR_REF: u8 = 9;

/// Parsed fixed metadata from a `GLXB` v1/v2/v3 shard header (O(1) without decompression).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlxbHeader {
    pub version: u16,
    pub encoding: u8,
    pub flags: u8,
    pub record_count: u32,
    pub raw_len: u32,
    pub payload_len: u32,
    pub min_timestamp_ms: u64,
    pub max_timestamp_ms: u64,
    pub crc32: u32,
}

impl GlxbHeader {
    /// Returns `true` if this shard's `[min_timestamp_ms, max_timestamp_ms]` overlaps `[from_ms, to_ms]`.
    pub fn overlaps_window(&self, from_ms: Option<u64>, to_ms: Option<u64>) -> bool {
        if self.version < JSONB_VERSION_V3 || self.record_count == 0 {
            return true;
        }
        if let Some(from) = from_ms {
            if self.max_timestamp_ms < from {
                return false;
            }
        }
        if let Some(to) = to_ms {
            if self.min_timestamp_ms > to {
                return false;
            }
        }
        true
    }
}

/// Deterministic FNV-1a shard assignment (exact parity with `dreambees-alpha::domain::lookup::jsonb`).
pub fn shard_index_for_id(id: &str, num_shards: usize) -> usize {
    let shards = num_shards.max(1);
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in id.as_bytes() {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    (hash as usize) % shards
}

/// UTC hourly time bucket (`YYYYMMDD-HH`) for composite time-epoch + hash sharding.
pub fn time_bucket_for_ms(timestamp_ms: u64) -> String {
    let secs = (timestamp_ms / 1000) as i64;
    let dt = Utc.timestamp_opt(secs, 0).single().unwrap_or_else(Utc::now);
    dt.format("%Y%m%d-%H").to_string()
}

/// Canonical R2 object key for a telemetry shard.
pub fn shard_key_for_partition(bucket: &str, shard_id: usize, seq: u64) -> String {
    format!("telemetry/shards/{bucket}/shard_{shard_id:04}_{seq:06}.glxb")
}

/// Inspects a `GLXB` header in O(1) without decompressing or parsing records.
pub fn inspect_glxb_header(bytes: &[u8]) -> Result<GlxbHeader, StudioError> {
    if bytes.len() < 10 {
        return Err(StudioError::BadRequest(
            "GLXB shard too short for header".to_string(),
        ));
    }
    if &bytes[0..4] != JSONB_MAGIC {
        return Err(StudioError::BadRequest(
            "invalid GLXB shard magic header".to_string(),
        ));
    }
    let version = u16::from_le_bytes([bytes[4], bytes[5]]);
    match version {
        JSONB_VERSION_V1 => {
            let count = u32::from_le_bytes([bytes[6], bytes[7], bytes[8], bytes[9]]);
            let body_len = (bytes.len() - 6) as u32;
            Ok(GlxbHeader {
                version,
                encoding: ENCODING_RAW,
                flags: 0,
                record_count: count,
                raw_len: body_len,
                payload_len: body_len,
                min_timestamp_ms: 0,
                max_timestamp_ms: u64::MAX,
                crc32: 0,
            })
        }
        JSONB_VERSION_V2 => {
            if bytes.len() < 11 {
                return Err(StudioError::BadRequest(
                    "GLXB v2 shard too short for header".to_string(),
                ));
            }
            let encoding = bytes[6];
            let raw_len = u32::from_le_bytes([bytes[7], bytes[8], bytes[9], bytes[10]]);
            Ok(GlxbHeader {
                version,
                encoding,
                flags: 0,
                record_count: 0,
                raw_len,
                payload_len: (bytes.len() - 11) as u32,
                min_timestamp_ms: 0,
                max_timestamp_ms: u64::MAX,
                crc32: 0,
            })
        }
        JSONB_VERSION_V3 => {
            if bytes.len() < GLXB_V3_HEADER_LEN {
                return Err(StudioError::BadRequest(
                    "GLXB v3 shard too short for 40-byte header".to_string(),
                ));
            }
            let encoding = bytes[6];
            let flags = bytes[7];
            let record_count = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
            let raw_len = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]);
            let payload_len = u32::from_le_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
            let min_timestamp_ms = u64::from_le_bytes(bytes[20..28].try_into().unwrap());
            let max_timestamp_ms = u64::from_le_bytes(bytes[28..36].try_into().unwrap());
            let crc32 = u32::from_le_bytes([bytes[36], bytes[37], bytes[38], bytes[39]]);
            if bytes.len() != GLXB_V3_HEADER_LEN + payload_len as usize {
                return Err(StudioError::BadRequest(format!(
                    "GLXB v3 length mismatch: file={} != header+payload={}",
                    bytes.len(),
                    GLXB_V3_HEADER_LEN + payload_len as usize
                )));
            }
            Ok(GlxbHeader {
                version,
                encoding,
                flags,
                record_count,
                raw_len,
                payload_len,
                min_timestamp_ms,
                max_timestamp_ms,
                crc32,
            })
        }
        other => Err(StudioError::BadRequest(format!(
            "unsupported GLXB shard version {other}"
        ))),
    }
}

fn encode_records_body_json<T: Serialize>(records: &[T]) -> Result<Vec<u8>, StudioError> {
    let count: u32 = records.len().try_into().map_err(|_| {
        StudioError::BadRequest("GLXB shard record count exceeds u32::MAX".to_string())
    })?;
    let mut body = Vec::with_capacity(4 + records.len() * 256);
    body.extend_from_slice(&count.to_le_bytes());
    for rec in records {
        let payload = serde_json::to_vec(rec)
            .map_err(|e| StudioError::Internal(format!("failed to serialize GLXB record: {e}")))?;
        let len: u32 = payload.len().try_into().map_err(|_| {
            StudioError::BadRequest("GLXB record exceeds u32::MAX bytes".to_string())
        })?;
        body.extend_from_slice(&len.to_le_bytes());
        body.extend_from_slice(&payload);
    }
    Ok(body)
}

fn decode_records_body_json<T: DeserializeOwned>(body: &[u8]) -> Result<Vec<T>, StudioError> {
    if body.len() < 4 {
        return Err(StudioError::BadRequest(
            "GLXB shard body too short for record count".to_string(),
        ));
    }
    let count = u32::from_le_bytes([body[0], body[1], body[2], body[3]]) as usize;
    if count > MAX_CONTAINER_LEN {
        return Err(StudioError::BadRequest(
            "GLXB shard record count exceeds safety cap".to_string(),
        ));
    }
    let mut out = Vec::with_capacity(count.min(4096));
    let mut pos = 4usize;
    for idx in 0..count {
        if pos + 4 > body.len() {
            return Err(StudioError::BadRequest(format!(
                "truncated GLXB record length at index {idx}"
            )));
        }
        let len =
            u32::from_le_bytes([body[pos], body[pos + 1], body[pos + 2], body[pos + 3]]) as usize;
        pos += 4;
        if pos + len > body.len() {
            return Err(StudioError::BadRequest(format!(
                "truncated GLXB record payload at index {idx}"
            )));
        }
        let rec: T = serde_json::from_slice(&body[pos..pos + len]).map_err(|e| {
            StudioError::BadRequest(format!("invalid GLXB record at index {idx}: {e}"))
        })?;
        out.push(rec);
        pos += len;
    }
    if pos != body.len() {
        return Err(StudioError::BadRequest(
            "GLXB trailing bytes after final record".to_string(),
        ));
    }
    Ok(out)
}

/// Encodes a `GLXB` v1 uncompressed shard (exact parity with `dreambees-alpha`).
pub fn encode_jsonb_shard<T: Serialize>(records: &[T]) -> Result<Vec<u8>, StudioError> {
    let body = encode_records_body_json(records)?;
    let mut buf = Vec::with_capacity(6 + body.len());
    buf.extend_from_slice(JSONB_MAGIC);
    buf.extend_from_slice(&JSONB_VERSION_V1.to_le_bytes());
    buf.extend_from_slice(&body);
    Ok(buf)
}

/// Encodes a `GLXB` v2 winner-take-all zlib shard (exact parity with `dreambees-alpha`).
pub fn encode_compressed_jsonb_shard<T: Serialize>(
    records: &[T],
) -> Result<(Vec<u8>, usize, bool), StudioError> {
    let raw_body = encode_records_body_json(records)?;
    let raw_len: u32 = raw_body
        .len()
        .try_into()
        .map_err(|_| StudioError::BadRequest("GLXB shard raw size exceeds u32::MAX".to_string()))?;
    let (encoding, payload) = compress_winner_take_all(&raw_body).map_err(StudioError::Internal)?;

    let mut out = Vec::with_capacity(11 + payload.len());
    out.extend_from_slice(JSONB_MAGIC);
    out.extend_from_slice(&JSONB_VERSION_V2.to_le_bytes());
    out.push(encoding);
    out.extend_from_slice(&raw_len.to_le_bytes());
    out.extend_from_slice(&payload);

    Ok((out, raw_body.len(), encoding != ENCODING_RAW))
}

/// Encodes a `GLXB` v3 Zenith Telemetry Shard:
/// - Structural key-dictionary interning + compact varint value stream (winner-take-all vs JSON)
/// - Adaptive zlib compression (`Fast` or `Balanced`, winner-take-all vs raw)
/// - 40-byte fixed header with `[min_timestamp_ms, max_timestamp_ms]`, `record_count`, and IEEE CRC32.
///
/// Returns `(encoded_bytes, header, raw_json_equivalent_bytes)`.
pub fn encode_telemetry_shard_v3<T: Serialize>(
    records: &[T],
    min_timestamp_ms: u64,
    max_timestamp_ms: u64,
    profile: CompressionProfile,
) -> Result<(Vec<u8>, GlxbHeader, usize), StudioError> {
    let record_count: u32 = records.len().try_into().map_err(|_| {
        StudioError::BadRequest("GLXB v3 record count exceeds u32::MAX".to_string())
    })?;

    // Compute plain JSON size for honest compression ratio accounting and fallback comparison.
    let plain_json_body = encode_records_body_json(records)?;
    let raw_json_equivalent = plain_json_body.len();

    // Try structural key + value string dictionary interning (winner-take-all vs JSON).
    let interned_body = encode_interned_records(records)?;
    let (flags, chosen_uncompressed) = if interned_body.len() < plain_json_body.len() {
        (FLAG_KEY_INTERNED | FLAG_STR_INTERNED, interned_body)
    } else {
        (0u8, plain_json_body)
    };

    let raw_len: u32 = chosen_uncompressed
        .len()
        .try_into()
        .map_err(|_| StudioError::BadRequest("GLXB v3 body exceeds u32::MAX".to_string()))?;
    let (encoding, payload) =
        compress_adaptive(&chosen_uncompressed, profile).map_err(StudioError::Internal)?;
    let payload_len: u32 = payload
        .len()
        .try_into()
        .map_err(|_| StudioError::BadRequest("GLXB v3 payload exceeds u32::MAX".to_string()))?;

    let mut out = Vec::with_capacity(GLXB_V3_HEADER_LEN + payload.len());
    out.extend_from_slice(JSONB_MAGIC);
    out.extend_from_slice(&JSONB_VERSION_V3.to_le_bytes());
    out.push(encoding);
    out.push(flags);
    out.extend_from_slice(&record_count.to_le_bytes());
    out.extend_from_slice(&raw_len.to_le_bytes());
    out.extend_from_slice(&payload_len.to_le_bytes());
    out.extend_from_slice(&min_timestamp_ms.to_le_bytes());
    out.extend_from_slice(&max_timestamp_ms.to_le_bytes());
    // Zero-allocation streaming IEEE CRC32 over header[0..36] + payload bytes.
    let mut crc_hasher = Crc32Hasher::new();
    crc_hasher.update(&out[0..36]);
    crc_hasher.update(&payload);
    let crc = crc_hasher.finalize();
    out.extend_from_slice(&crc.to_le_bytes());
    out.extend_from_slice(&payload);

    let header = GlxbHeader {
        version: JSONB_VERSION_V3,
        encoding,
        flags,
        record_count,
        raw_len,
        payload_len,
        min_timestamp_ms,
        max_timestamp_ms,
        crc32: crc,
    };
    Ok((out, header, raw_json_equivalent))
}

/// Decodes any `GLXB` v1, v2, or v3 shard with default decompression bomb budget.
pub fn decode_jsonb_shard<T: DeserializeOwned>(bytes: &[u8]) -> Result<Vec<T>, StudioError> {
    decode_jsonb_shard_with_budget(bytes, DecompressionBudget::default())
}

/// Decodes any `GLXB` v1, v2, or v3 shard with explicit decompression budget & full CRC32 verification.
pub fn decode_jsonb_shard_with_budget<T: DeserializeOwned>(
    bytes: &[u8],
    budget: DecompressionBudget,
) -> Result<Vec<T>, StudioError> {
    let header = inspect_glxb_header(bytes)?;
    match header.version {
        JSONB_VERSION_V1 => decode_records_body_json(&bytes[6..]),
        JSONB_VERSION_V2 => {
            let raw_body = decompress_checked_with_budget(
                header.encoding,
                header.raw_len as usize,
                &bytes[11..],
                budget,
            )
            .map_err(StudioError::BadRequest)?;
            decode_records_body_json(&raw_body)
        }
        JSONB_VERSION_V3 => {
            let payload = &bytes[GLXB_V3_HEADER_LEN..];
            let mut crc_hasher = Crc32Hasher::new();
            crc_hasher.update(&bytes[0..36]);
            crc_hasher.update(payload);
            let actual_crc = crc_hasher.finalize();
            if actual_crc != header.crc32 {
                return Err(StudioError::BadRequest(format!(
                    "GLXB v3 CRC32 mismatch: expected 0x{:08x}, got 0x{:08x}",
                    header.crc32, actual_crc
                )));
            }
            let raw_body = decompress_checked_with_budget(
                header.encoding,
                header.raw_len as usize,
                payload,
                budget,
            )
            .map_err(StudioError::BadRequest)?;

            let records: Vec<T> = if (header.flags & FLAG_KEY_INTERNED) != 0 {
                decode_interned_records(&raw_body)?
            } else {
                decode_records_body_json(&raw_body)?
            };
            if records.len() != header.record_count as usize {
                return Err(StudioError::BadRequest(format!(
                    "GLXB v3 record count mismatch: header={}, decoded={}",
                    header.record_count,
                    records.len()
                )));
            }
            Ok(records)
        }
        other => Err(StudioError::BadRequest(format!(
            "unsupported GLXB shard version {other}"
        ))),
    }
}

// ---------------------------------------------------------------------------
// Lossless Structural Key-Dictionary Interned Value Codec (for GLXB v3)
// ---------------------------------------------------------------------------

fn write_varuint(out: &mut Vec<u8>, mut v: u64) {
    while v >= 0x80 {
        out.push(((v as u8) & 0x7F) | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

fn read_varuint(buf: &[u8], pos: &mut usize) -> Result<u64, StudioError> {
    let mut result = 0u64;
    let mut shift = 0u32;
    loop {
        let b = *buf
            .get(*pos)
            .ok_or_else(|| StudioError::BadRequest("unexpected EOF reading varint".to_string()))?;
        *pos += 1;
        if shift >= 64 || (shift == 63 && (b & 0x7F) > 1) {
            return Err(StudioError::BadRequest("varint overflow".to_string()));
        }
        result |= ((b & 0x7F) as u64) << shift;
        if (b & 0x80) == 0 {
            return Ok(result);
        }
        shift += 7;
    }
}

fn zigzag_encode(v: i64) -> u64 {
    ((v << 1) ^ (v >> 63)) as u64
}

fn zigzag_decode(v: u64) -> i64 {
    ((v >> 1) as i64) ^ (-((v & 1) as i64))
}

struct KeyInterner {
    index: HashMap<String, u64>,
    keys: Vec<String>,
}

impl KeyInterner {
    fn new() -> Self {
        Self {
            index: HashMap::new(),
            keys: Vec::new(),
        }
    }

    fn intern(&mut self, key: &str) -> Result<u64, StudioError> {
        if let Some(&id) = self.index.get(key) {
            return Ok(id);
        }
        if self.keys.len() >= MAX_KEY_COUNT {
            return Err(StudioError::BadRequest(
                "GLXB key dictionary exceeds safety cap".to_string(),
            ));
        }
        let id = self.keys.len() as u64;
        self.keys.push(key.to_string());
        self.index.insert(key.to_string(), id);
        Ok(id)
    }
}

fn encode_value_interned(
    val: &Value,
    interner: &mut KeyInterner,
    out: &mut Vec<u8>,
    depth: usize,
) -> Result<(), StudioError> {
    if depth > MAX_NESTING_DEPTH {
        return Err(StudioError::BadRequest(
            "GLXB value nesting depth exceeds safety cap".to_string(),
        ));
    }
    match val {
        Value::Null => out.push(TAG_NULL),
        Value::Bool(false) => out.push(TAG_FALSE),
        Value::Bool(true) => out.push(TAG_TRUE),
        Value::Number(n) => {
            if let Some(u) = n.as_u64() {
                out.push(TAG_U64);
                write_varuint(out, u);
            } else if let Some(i) = n.as_i64() {
                out.push(TAG_I64);
                write_varuint(out, zigzag_encode(i));
            } else if let Some(f) = n.as_f64() {
                out.push(TAG_F64);
                out.extend_from_slice(&f.to_le_bytes());
            } else {
                out.push(TAG_NULL);
            }
        }
        Value::String(s) => {
            if s.len() <= MAX_INTERNED_VALUE_STR_LEN {
                if let Ok(sid) = interner.intern(s) {
                    out.push(TAG_STR_REF);
                    write_varuint(out, sid);
                    return Ok(());
                }
            }
            out.push(TAG_STR);
            write_varuint(out, s.len() as u64);
            out.extend_from_slice(s.as_bytes());
        }
        Value::Array(arr) => {
            out.push(TAG_ARRAY);
            write_varuint(out, arr.len() as u64);
            for elem in arr {
                encode_value_interned(elem, interner, out, depth + 1)?;
            }
        }
        Value::Object(map) => {
            out.push(TAG_OBJECT);
            write_varuint(out, map.len() as u64);
            for (k, v) in map {
                let kid = interner.intern(k)?;
                write_varuint(out, kid);
                encode_value_interned(v, interner, out, depth + 1)?;
            }
        }
    }
    Ok(())
}

fn decode_value_interned(
    buf: &[u8],
    pos: &mut usize,
    keys: &[&str],
    depth: usize,
) -> Result<Value, StudioError> {
    if depth > MAX_NESTING_DEPTH {
        return Err(StudioError::BadRequest(
            "GLXB value nesting depth exceeds safety cap".to_string(),
        ));
    }
    let tag = *buf
        .get(*pos)
        .ok_or_else(|| StudioError::BadRequest("unexpected EOF reading value tag".to_string()))?;
    *pos += 1;
    match tag {
        TAG_NULL => Ok(Value::Null),
        TAG_FALSE => Ok(Value::Bool(false)),
        TAG_TRUE => Ok(Value::Bool(true)),
        TAG_I64 => {
            let z = read_varuint(buf, pos)?;
            Ok(Value::Number(Number::from(zigzag_decode(z))))
        }
        TAG_U64 => {
            let u = read_varuint(buf, pos)?;
            Ok(Value::Number(Number::from(u)))
        }
        TAG_F64 => {
            let slice = buf
                .get(*pos..*pos + 8)
                .ok_or_else(|| StudioError::BadRequest("unexpected EOF reading f64".to_string()))?;
            *pos += 8;
            let f = f64::from_le_bytes(slice.try_into().unwrap());
            let num = Number::from_f64(f)
                .ok_or_else(|| StudioError::BadRequest("non-finite f64 in GLXB".to_string()))?;
            Ok(Value::Number(num))
        }
        TAG_STR => {
            let len = read_varuint(buf, pos)? as usize;
            let slice = buf.get(*pos..*pos + len).ok_or_else(|| {
                StudioError::BadRequest("unexpected EOF reading string".to_string())
            })?;
            *pos += len;
            let s = std::str::from_utf8(slice).map_err(|e| {
                StudioError::BadRequest(format!("invalid UTF-8 in GLXB string: {e}"))
            })?;
            Ok(Value::String(s.to_string()))
        }
        TAG_STR_REF => {
            let sid = read_varuint(buf, pos)? as usize;
            let s = *keys.get(sid).ok_or_else(|| {
                StudioError::BadRequest(format!("GLXB string ref id {sid} out of bounds"))
            })?;
            Ok(Value::String(s.to_string()))
        }
        TAG_ARRAY => {
            let len = read_varuint(buf, pos)? as usize;
            if len > MAX_CONTAINER_LEN {
                return Err(StudioError::BadRequest(
                    "GLXB array length exceeds safety cap".to_string(),
                ));
            }
            let mut arr = Vec::with_capacity(len.min(1024));
            for _ in 0..len {
                arr.push(decode_value_interned(buf, pos, keys, depth + 1)?);
            }
            Ok(Value::Array(arr))
        }
        TAG_OBJECT => {
            let len = read_varuint(buf, pos)? as usize;
            if len > MAX_CONTAINER_LEN {
                return Err(StudioError::BadRequest(
                    "GLXB object length exceeds safety cap".to_string(),
                ));
            }
            let mut map = Map::with_capacity(len.min(64));
            for _ in 0..len {
                let kid = read_varuint(buf, pos)? as usize;
                let key = *keys.get(kid).ok_or_else(|| {
                    StudioError::BadRequest(format!("GLXB key id {kid} out of bounds"))
                })?;
                let val = decode_value_interned(buf, pos, keys, depth + 1)?;
                map.insert(key.to_string(), val);
            }
            Ok(Value::Object(map))
        }
        other => Err(StudioError::BadRequest(format!(
            "unknown GLXB value tag {other}"
        ))),
    }
}

fn encode_interned_records<T: Serialize>(records: &[T]) -> Result<Vec<u8>, StudioError> {
    let mut interner = KeyInterner::new();
    let mut values_buf = Vec::with_capacity(records.len() * 128);
    write_varuint(&mut values_buf, records.len() as u64);
    for rec in records {
        let val = serde_json::to_value(rec).map_err(|e| {
            StudioError::Internal(format!("failed converting record to Value: {e}"))
        })?;
        encode_value_interned(&val, &mut interner, &mut values_buf, 0)?;
    }

    let mut out = Vec::with_capacity(values_buf.len() + interner.keys.len() * 16 + 8);
    write_varuint(&mut out, interner.keys.len() as u64);
    for key in &interner.keys {
        write_varuint(&mut out, key.len() as u64);
        out.extend_from_slice(key.as_bytes());
    }
    out.extend_from_slice(&values_buf);
    Ok(out)
}

fn decode_interned_records<T: DeserializeOwned>(body: &[u8]) -> Result<Vec<T>, StudioError> {
    let mut pos = 0usize;
    let key_count = read_varuint(body, &mut pos)? as usize;
    if key_count > MAX_KEY_COUNT {
        return Err(StudioError::BadRequest(
            "GLXB key dictionary exceeds safety cap".to_string(),
        ));
    }
    let mut keys = Vec::with_capacity(key_count.min(512));
    for _ in 0..key_count {
        let len = read_varuint(body, &mut pos)? as usize;
        let slice = body
            .get(pos..pos + len)
            .ok_or_else(|| StudioError::BadRequest("unexpected EOF reading key".to_string()))?;
        pos += len;
        let k = std::str::from_utf8(slice)
            .map_err(|e| StudioError::BadRequest(format!("invalid UTF-8 in key table: {e}")))?;
        keys.push(k);
    }

    let record_count = read_varuint(body, &mut pos)? as usize;
    if record_count > MAX_CONTAINER_LEN {
        return Err(StudioError::BadRequest(
            "GLXB interned record count exceeds safety cap".to_string(),
        ));
    }
    let mut out = Vec::with_capacity(record_count.min(4096));
    for _ in 0..record_count {
        let val = decode_value_interned(body, &mut pos, &keys, 0)?;
        let rec: T = serde_json::from_value(val).map_err(|e| {
            StudioError::BadRequest(format!("failed deserializing GLXB record: {e}"))
        })?;
        out.push(rec);
    }
    if pos != body.len() {
        return Err(StudioError::BadRequest(
            "GLXB interned payload has trailing bytes".to_string(),
        ));
    }
    Ok(out)
}
