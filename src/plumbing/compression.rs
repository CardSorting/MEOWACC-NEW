// [LAYER: PLUMBING]
//! Zenith adaptive compression/decompression engine evolved from dreambees-alpha & HEAV3NS-MICRO.
//!
//! Raises the original ceiling with:
//! - Backward-compatible `ENCODING_RAW (0)` and `ENCODING_ZLIB (1)` winner-take-all framing.
//! - Cold-compaction `ENCODING_ZLIB_BALANCED (2)` (`Compression::default()`) for denser sealed shards.
//! - Hard decompression-bomb defenses (`DecompressionBudget`: absolute cap + expansion ratio cap +
//!   bounded initial allocation so a forged `expected_raw_len` header can never OOM-panic).
//! - Pure-Rust IEEE CRC32 (`crc32_ieee`) for standalone frame integrity verification.

use std::io::{Read, Write};

use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use flate2::Compression;

pub const ENCODING_RAW: u8 = 0;
pub const ENCODING_ZLIB: u8 = 1;
pub const ENCODING_ZLIB_BALANCED: u8 = 2;

/// Default maximum decompressed shard payload (64 MiB).
pub const DEFAULT_MAX_DECOMPRESSED_BYTES: usize = 64 * 1024 * 1024;
/// Default maximum decompression ratio for payloads > 4 KiB (prevents zip bombs).
pub const DEFAULT_MAX_EXPANSION_RATIO: usize = 128;
/// Initial allocation ceiling to prevent forged-header OOM attacks before stream verification.
const INITIAL_ALLOC_CAP: usize = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompressionProfile {
    /// Low-latency hot streaming path (`Compression::fast()`).
    Fast,
    /// Higher-density cold shard / compaction path (`Compression::default()`).
    Balanced,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecompressionBudget {
    pub max_uncompressed_bytes: usize,
    pub max_expansion_ratio: usize,
}

impl Default for DecompressionBudget {
    fn default() -> Self {
        Self {
            max_uncompressed_bytes: DEFAULT_MAX_DECOMPRESSED_BYTES,
            max_expansion_ratio: DEFAULT_MAX_EXPANSION_RATIO,
        }
    }
}

impl DecompressionBudget {
    pub fn validate(&self, compressed_len: usize, expected_raw_len: usize) -> Result<(), String> {
        if expected_raw_len > self.max_uncompressed_bytes {
            return Err(format!(
                "DECOMPRESS_BUDGET_EXCEEDED: expected_raw_len ({expected_raw_len}) > limit ({})",
                self.max_uncompressed_bytes
            ));
        }
        // Only enforce expansion ratio when expected output is non-trivial (> 16 KiB)
        // so tiny highly repetitive payloads (e.g. repeated JSON zeroes) are never false-positived.
        if expected_raw_len > 16 * 1024 {
            let denom = compressed_len.max(1);
            let max_allowed = denom.saturating_mul(self.max_expansion_ratio);
            if expected_raw_len > max_allowed {
                return Err(format!(
                    "DECOMPRESS_BOMB_REJECTED: ratio {}x exceeds cap {}x ({compressed_len}B -> {expected_raw_len}B)",
                    expected_raw_len / denom,
                    self.max_expansion_ratio
                ));
            }
        }
        Ok(())
    }
}

/// Winner-take-all zlib compression (exact parity with `dreambees-alpha::plumbing::compression`).
pub fn compress_winner_take_all(raw: &[u8]) -> Result<(u8, Vec<u8>), String> {
    compress_adaptive(raw, CompressionProfile::Fast)
}

/// Winner-take-all adaptive compression supporting both hot (`Fast`) and cold (`Balanced`) profiles.
/// Only returns a compressed encoding if the compressed payload is strictly smaller than `raw.len()`.
pub fn compress_adaptive(raw: &[u8], profile: CompressionProfile) -> Result<(u8, Vec<u8>), String> {
    if raw.len() <= 16 {
        return Ok((ENCODING_RAW, raw.to_vec()));
    }
    let (level, encoding) = match profile {
        CompressionProfile::Fast => (Compression::fast(), ENCODING_ZLIB),
        CompressionProfile::Balanced => (Compression::default(), ENCODING_ZLIB_BALANCED),
    };
    let mut enc = ZlibEncoder::new(Vec::with_capacity(raw.len().min(INITIAL_ALLOC_CAP)), level);
    enc.write_all(raw)
        .map_err(|e| format!("ZLIB_WRITE_FAILED: {e}"))?;
    let compressed = enc
        .finish()
        .map_err(|e| format!("ZLIB_FINALIZE_FAILED: {e}"))?;
    if compressed.len() < raw.len() {
        Ok((encoding, compressed))
    } else {
        Ok((ENCODING_RAW, raw.to_vec()))
    }
}

/// Checked decompression with default bomb-protection budget, exact length check, and zero trailing bytes.
pub fn decompress_checked(
    encoding: u8,
    expected_raw_len: usize,
    payload: &[u8],
) -> Result<Vec<u8>, String> {
    decompress_checked_with_budget(
        encoding,
        expected_raw_len,
        payload,
        DecompressionBudget::default(),
    )
}

/// Checked decompression enforcing explicit `DecompressionBudget` before allocating output memory.
pub fn decompress_checked_with_budget(
    encoding: u8,
    expected_raw_len: usize,
    payload: &[u8],
    budget: DecompressionBudget,
) -> Result<Vec<u8>, String> {
    match encoding {
        ENCODING_RAW => {
            if expected_raw_len > budget.max_uncompressed_bytes {
                return Err(format!(
                    "DECOMPRESS_BUDGET_EXCEEDED: raw length ({expected_raw_len}) > limit ({})",
                    budget.max_uncompressed_bytes
                ));
            }
            if payload.len() != expected_raw_len {
                return Err(format!(
                    "RAW_LENGTH_MISMATCH: expected {expected_raw_len}, got {}",
                    payload.len()
                ));
            }
            Ok(payload.to_vec())
        }
        ENCODING_ZLIB | ENCODING_ZLIB_BALANCED => {
            budget.validate(payload.len(), expected_raw_len)?;
            let mut decoder = ZlibDecoder::new(payload);
            // Never trust header length for initial allocation — cap at 64 KiB and grow lazily.
            let mut out = Vec::with_capacity(expected_raw_len.min(INITIAL_ALLOC_CAP));
            let mut buf = [0u8; 8192];
            loop {
                let n = decoder
                    .read(&mut buf)
                    .map_err(|e| format!("ZLIB_DECODE_FAILED: {e}"))?;
                if n == 0 {
                    break;
                }
                if out.len().saturating_add(n) > expected_raw_len {
                    return Err(
                        "ZLIB_LENGTH_EXCEEDED: decompressed bytes exceed expected_raw_len"
                            .to_string(),
                    );
                }
                out.extend_from_slice(&buf[..n]);
            }
            if out.len() != expected_raw_len {
                return Err(format!(
                    "ZLIB_TRUNCATED: decoded {} != expected {expected_raw_len}",
                    out.len()
                ));
            }
            if decoder.total_in() as usize != payload.len() {
                return Err(
                    "ZLIB_TRAILING_DATA: unexpected trailing bytes after zlib stream".to_string(),
                );
            }
            Ok(out)
        }
        other => Err(format!("UNSUPPORTED_ENCODING: {other}")),
    }
}

/// Pure-Rust streaming IEEE 802.3 CRC32 hasher (zero heap allocation across disjoint slices).
#[derive(Debug, Clone, Copy)]
pub struct Crc32Hasher {
    state: u32,
}

impl Default for Crc32Hasher {
    fn default() -> Self {
        Self::new()
    }
}

impl Crc32Hasher {
    const TABLE: [u32; 256] = build_crc32_table();

    pub const fn new() -> Self {
        Self { state: 0xFFFF_FFFF }
    }

    #[inline]
    pub fn update(&mut self, bytes: &[u8]) {
        let mut crc = self.state;
        for &b in bytes {
            let idx = ((crc ^ (b as u32)) & 0xFF) as usize;
            crc = (crc >> 8) ^ Self::TABLE[idx];
        }
        self.state = crc;
    }

    #[inline]
    pub const fn finalize(self) -> u32 {
        !self.state
    }
}

/// Pure-Rust IEEE 802.3 CRC32 (polynomial `0xEDB88320`), zero external dependencies.
pub fn crc32_ieee(bytes: &[u8]) -> u32 {
    let mut h = Crc32Hasher::new();
    h.update(bytes);
    h.finalize()
}

const fn build_crc32_table() -> [u32; 256] {
    let mut table = [0u32; 256];
    let mut i = 0usize;
    while i < 256 {
        let mut crc = i as u32;
        let mut bit = 0;
        while bit < 8 {
            if (crc & 1) != 0 {
                crc = (crc >> 1) ^ 0xEDB8_8320;
            } else {
                crc >>= 1;
            }
            bit += 1;
        }
        table[i] = crc;
        i += 1;
    }
    table
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc32_matches_ieee_standard_check_vector() {
        assert_eq!(crc32_ieee(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32_ieee(b""), 0x0000_0000);
    }

    #[test]
    fn winner_take_all_and_balanced_roundtrip() {
        let repetitive = "heav3ns-micro-telemetry-frame-".repeat(200);
        let (enc_fast, comp_fast) =
            compress_adaptive(repetitive.as_bytes(), CompressionProfile::Fast).unwrap();
        let (enc_bal, comp_bal) =
            compress_adaptive(repetitive.as_bytes(), CompressionProfile::Balanced).unwrap();
        assert_eq!(enc_fast, ENCODING_ZLIB);
        assert_eq!(enc_bal, ENCODING_ZLIB_BALANCED);
        assert!(comp_bal.len() <= comp_fast.len());
        assert_eq!(
            decompress_checked(enc_fast, repetitive.len(), &comp_fast).unwrap(),
            repetitive.as_bytes()
        );
        assert_eq!(
            decompress_checked(enc_bal, repetitive.len(), &comp_bal).unwrap(),
            repetitive.as_bytes()
        );
    }

    #[test]
    fn rejects_trailing_bytes_and_forged_bomb_headers() {
        let data = b"hello telemetry world hello telemetry world hello telemetry world";
        let (enc, mut comp) = compress_winner_take_all(data).unwrap();
        assert_eq!(enc, ENCODING_ZLIB);

        // Forged 2 GiB header must be rejected before allocation!
        let bomb_err = decompress_checked(enc, 2 * 1024 * 1024 * 1024, &comp).unwrap_err();
        assert!(bomb_err.contains("DECOMPRESS_BUDGET_EXCEEDED"));

        // Trailing garbage must be rejected
        comp.push(0xFF);
        let trail_err = decompress_checked(enc, data.len(), &comp).unwrap_err();
        assert!(trail_err.contains("ZLIB_TRAILING_DATA"));
    }
}
