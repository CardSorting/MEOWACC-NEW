// [LAYER: PLUMBING]
//! Pure, stateless utilities: poison-resilient sync, SHA-256/constant-time crypto,
//! zenith adaptive compression/decompression with CRC32 & bomb guards, O(1) intrusive LRU,
//! and fixed-memory HDR latency histograms.
//!
//! Leaf dependency layer: zero imports from Domain, Core, Infrastructure, or UI.

pub mod compression;
pub mod crypto;
pub mod cua_vod_codec;
pub mod histogram;
pub mod lru;
pub mod sync;

pub use self::compression::{
    compress_adaptive, compress_winner_take_all, crc32_ieee, decompress_checked,
    decompress_checked_with_budget, CompressionProfile, Crc32Hasher, DecompressionBudget,
    ENCODING_RAW, ENCODING_ZLIB, ENCODING_ZLIB_BALANCED,
};
pub use self::crypto::{
    constant_time_dummy_verify, constant_time_eq, constant_time_eq_fixed, hash_password_salted,
    hmac_sha256, random_session_token, sha256_hex, verify_password_salted,
};
pub use self::histogram::{HdrHistogram, LatencyPercentiles};
pub use self::lru::IntrusiveLru;
pub use self::sync::{
    BufferPool, BufferPoolSnapshot, SharedState, SlidingWindowRateLimiter, StripedLocks,
    StripedMapPool,
};
