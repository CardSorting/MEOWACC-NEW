// [LAYER: PLUMBING]
//! Stateless cryptographic helpers: SHA-256 digests, RFC 2104 HMAC-SHA256, constant-time
//! length-equalized equality, salted PBKDF2-HMAC-SHA256 password hashing (GALXAI Edge format),
//! dummy timing-attack guard, and CSPRNG session token generation.

use std::sync::OnceLock;

use sha2::{Digest, Sha256};
use uuid::Uuid;

const PBKDF2_ITERATIONS: u32 = 100_000;
const MAX_PBKDF2_ITERATIONS: u32 = 500_000;

/// Computes the lowercase hex-encoded SHA-256 digest of `input`.
pub fn sha256_hex(input: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input);
    hex::encode(hasher.finalize())
}

#[derive(Clone)]
struct HmacSha256Midstate {
    inner: Sha256,
    outer: Sha256,
}

impl HmacSha256Midstate {
    fn new(key: &[u8]) -> Self {
        let mut k_pad = [0u8; 64];
        if key.len() > 64 {
            let digest = Sha256::digest(key);
            k_pad[..32].copy_from_slice(&digest);
        } else {
            k_pad[..key.len()].copy_from_slice(key);
        }
        let mut ipad = [0x36u8; 64];
        let mut opad = [0x5cu8; 64];
        for i in 0..64 {
            ipad[i] ^= k_pad[i];
            opad[i] ^= k_pad[i];
        }
        let mut inner = Sha256::new();
        inner.update(ipad);
        let mut outer = Sha256::new();
        outer.update(opad);
        Self { inner, outer }
    }

    fn mac(&self, data: &[u8]) -> [u8; 32] {
        let mut inner = self.inner.clone();
        inner.update(data);
        let inner_digest = inner.finalize();

        let mut outer = self.outer.clone();
        outer.update(inner_digest);
        outer.finalize().into()
    }
}

/// Computes RFC 2104 HMAC-SHA256 over `data` using `key`.
pub fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    HmacSha256Midstate::new(key).mac(data)
}

/// Constant-time comparison for fixed-length buffers.
pub fn constant_time_eq_fixed(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= std::hint::black_box(x ^ y);
    }
    std::hint::black_box(diff) == 0
}

/// Constant-time byte-slice comparison equalizing lengths via keyed HMAC-SHA256 midstate.
pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    static CT_MIDSTATE: OnceLock<HmacSha256Midstate> = OnceLock::new();
    let mid = CT_MIDSTATE.get_or_init(|| HmacSha256Midstate::new(b"meowacc-constant-time-eq-v1"));
    let ha = mid.mac(a);
    let hb = mid.mac(b);
    let mut diff = ((a.len() ^ b.len()) != 0) as u8;
    for i in 0..32 {
        diff |= std::hint::black_box(ha[i] ^ hb[i]);
    }
    std::hint::black_box(diff) == 0
}

fn pbkdf2_hmac_sha256_block(password: &[u8], salt: &[u8], iterations: u32) -> [u8; 32] {
    let mut block_input = Vec::with_capacity(salt.len() + 4);
    block_input.extend_from_slice(salt);
    block_input.extend_from_slice(&1u32.to_be_bytes());
    let hmac = HmacSha256Midstate::new(password);
    let mut u = hmac.mac(&block_input);
    let mut t = u;
    for _ in 1..iterations {
        u = hmac.mac(&u);
        for (dst, src) in t.iter_mut().zip(u.iter()) {
            *dst ^= *src;
        }
    }
    t
}

/// Generates a salted PBKDF2-HMAC-SHA256 password hash (`pbkdf2$<iters>$<salt_hex>$<dk_hex>`).
pub fn hash_password_salted(password: &str) -> Result<String, String> {
    if password.len() < 8 || password.len() > 256 {
        return Err("password must be between 8 and 256 characters".to_string());
    }
    // 128 bits of CSPRNG entropy via UUID v4 (`getrandom`)
    let salt = *Uuid::new_v4().as_bytes();
    let dk = pbkdf2_hmac_sha256_block(password.as_bytes(), &salt, PBKDF2_ITERATIONS);
    Ok(format!(
        "pbkdf2${PBKDF2_ITERATIONS}${}${}",
        hex::encode(salt),
        hex::encode(dk)
    ))
}

/// Verifies a candidate password against a stored `pbkdf2$` hash in constant time.
pub fn verify_password_salted(password: &str, stored: &str) -> bool {
    if password.len() > 256 {
        return false;
    }
    let mut parts = stored.split('$');
    let Some("pbkdf2") = parts.next() else {
        return false;
    };
    let Some(iter_str) = parts.next() else {
        return false;
    };
    let Some(salt_hex) = parts.next() else {
        return false;
    };
    let Some(expected_hex) = parts.next() else {
        return false;
    };
    if parts.next().is_some() {
        return false;
    }
    let Ok(iterations) = iter_str.parse::<u32>() else {
        return false;
    };
    if iterations == 0 || iterations > MAX_PBKDF2_ITERATIONS {
        return false;
    }
    let Ok(salt) = hex::decode(salt_hex) else {
        return false;
    };
    if salt.is_empty() || expected_hex.len() != 64 {
        return false;
    }
    let dk = pbkdf2_hmac_sha256_block(password.as_bytes(), &salt, iterations);
    let actual_hex = hex::encode(dk);
    let mut expected_lower = [0u8; 64];
    for (dst, src) in expected_lower
        .iter_mut()
        .zip(expected_hex.as_bytes().iter())
    {
        *dst = src.to_ascii_lowercase();
    }
    constant_time_eq_fixed(actual_hex.as_bytes(), &expected_lower)
}

/// Executes a dummy PBKDF2 verification to equalize timing on unknown-email logins.
pub fn constant_time_dummy_verify(password: &str) {
    static DUMMY_HASH: OnceLock<String> = OnceLock::new();
    let dummy = DUMMY_HASH.get_or_init(|| {
        hash_password_salted("meowacc-dummy-timing-guard-2026").unwrap_or_else(|_| {
            format!(
                "pbkdf2${PBKDF2_ITERATIONS}$00112233445566778899aabbccddeeff${}",
                "0".repeat(64)
            )
        })
    });
    let _ = verify_password_salted(password, dummy);
}

/// Generates a 256-bit cryptographically random token with namespace prefix (`meow_sess_`, `meow_tok_`).
pub fn random_session_token(prefix: &str) -> String {
    let mut bytes = [0u8; 32];
    bytes[..16].copy_from_slice(Uuid::new_v4().as_bytes());
    bytes[16..].copy_from_slice(Uuid::new_v4().as_bytes());
    format!("{prefix}{}", hex::encode(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_hex_matches_known_vector() {
        let digest = sha256_hex(b"meowacc");
        assert_eq!(digest.len(), 64);
        assert!(digest
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')));
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }

    #[test]
    fn constant_time_eq_checks_length_and_bytes() {
        assert!(constant_time_eq(b"secret", b"secret"));
        assert!(!constant_time_eq(b"secret", b"secrex"));
        assert!(!constant_time_eq(b"secret", b"short"));
    }

    #[test]
    fn pbkdf2_salted_password_hash_verifies_and_rejects_mismatch() {
        let h1 = hash_password_salted("ZenithOps#2026").unwrap();
        let h2 = hash_password_salted("ZenithOps#2026").unwrap();
        assert!(h1.starts_with("pbkdf2$"));
        assert_ne!(h1, h2);
        assert!(verify_password_salted("ZenithOps#2026", &h1));
        assert!(!verify_password_salted("WrongPass#2026", &h1));
    }
}
