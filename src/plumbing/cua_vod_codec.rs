// [LAYER: PLUMBING]
//! Pure stateless codecs for lightweight CUA Session VODs:
//! - Safe session ID & container format validation
//! - Fail-closed ISO BMFF MP4 (standard `ftyp+moov+mdat` & fragmented `ftyp+moov+moof`) and WebM EBML validation
//! - RFC 7233 HTTP `Range` parsing with bounded chunk cap
//! - Defense-in-depth raw secret scanner for synchronized CUA timelines.

pub const MAX_CUA_VOD_BYTES: usize = 64 * 1024 * 1024;
pub const MAX_CUA_VOD_PART_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_CUA_VOD_TIMELINE_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_CUA_VOD_STREAM_CHUNK_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_CUA_VOD_PARTS: u32 = 256;

pub fn validate_cua_vod_session_id(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.len() < 4 || trimmed.len() > 96 {
        return Err("session_id must be 4..=96 characters".to_string());
    }
    if trimmed.contains("..") {
        return Err("session_id must not contain '..'".to_string());
    }
    if !trimmed
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphanumeric())
        || !trimmed
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    {
        return Err("session_id contains invalid characters".to_string());
    }
    Ok(trimmed.to_string())
}

pub fn normalize_cua_vod_container_format(raw: &str) -> Result<&'static str, String> {
    let mime = raw
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    match mime.as_str() {
        "video/mp4" => Ok("video/mp4"),
        "video/webm" => Ok("video/webm"),
        _ => Err(format!(
            "unsupported CUA VOD container format '{raw}' (allowed: video/mp4, video/webm)"
        )),
    }
}

pub fn validate_cua_vod_container_bytes(content_type: &str, bytes: &[u8]) -> Result<(), String> {
    if bytes.len() < 32 {
        return Err("CUA VOD payload too short (< 32 bytes)".to_string());
    }
    if bytes.len() > MAX_CUA_VOD_BYTES {
        return Err(format!(
            "CUA VOD payload exceeds lightweight ceiling ({MAX_CUA_VOD_BYTES} bytes)"
        ));
    }
    match normalize_cua_vod_container_format(content_type)? {
        "video/mp4" => validate_mp4_boxes(bytes),
        "video/webm" => validate_webm_ebml(bytes),
        _ => Err("unsupported container format".to_string()),
    }
}

fn validate_mp4_boxes(bytes: &[u8]) -> Result<(), String> {
    let mut pos = 0usize;
    let mut saw_ftyp = false;
    let mut saw_moov = false;
    let mut saw_payload = false;
    let mut boxes = 0usize;

    while pos + 8 <= bytes.len() && boxes < 8192 {
        let size32 =
            u32::from_be_bytes([bytes[pos], bytes[pos + 1], bytes[pos + 2], bytes[pos + 3]]);
        let box_type = &bytes[pos + 4..pos + 8];
        let (box_size, header_len) = if size32 == 1 {
            if pos + 16 > bytes.len() {
                return Err("truncated 64-bit MP4 box header".to_string());
            }
            let size64 = u64::from_be_bytes([
                bytes[pos + 8],
                bytes[pos + 9],
                bytes[pos + 10],
                bytes[pos + 11],
                bytes[pos + 12],
                bytes[pos + 13],
                bytes[pos + 14],
                bytes[pos + 15],
            ]);
            if size64 > MAX_CUA_VOD_BYTES as u64 {
                return Err("MP4 64-bit box size exceeds lightweight ceiling".to_string());
            }
            (size64 as usize, 16usize)
        } else if size32 == 0 {
            (bytes.len() - pos, 8usize)
        } else {
            (size32 as usize, 8usize)
        };

        if box_size < header_len || pos.saturating_add(box_size) > bytes.len() {
            return Err(format!("corrupt or truncated MP4 box at offset {pos}"));
        }
        if pos == 0 && box_type != b"ftyp" {
            return Err("invalid MP4 container: missing leading 'ftyp' box".to_string());
        }
        match box_type {
            b"ftyp" => saw_ftyp = true,
            b"moov" => {
                if box_size <= header_len {
                    return Err("corrupt MP4 container: empty 'moov' box".to_string());
                }
                saw_moov = true;
            }
            b"mdat" | b"moof" => saw_payload = true,
            _ => {}
        }
        pos += box_size;
        boxes += 1;
    }

    if !saw_ftyp || !saw_moov || !saw_payload || pos != bytes.len() {
        return Err(format!(
            "incomplete MP4/fMP4 container (ftyp={saw_ftyp}, moov={saw_moov}, payload={saw_payload}, parsed={pos}/{})",
            bytes.len()
        ));
    }
    Ok(())
}

fn validate_webm_ebml(bytes: &[u8]) -> Result<(), String> {
    if bytes.len() < 32 || bytes[0..4] != [0x1a, 0x45, 0xdf, 0xa3] {
        return Err("invalid WebM container: missing EBML magic header".to_string());
    }
    let window = &bytes[..bytes.len().min(4096)];
    let has_webm = window.windows(4).any(|w| w == b"webm");
    let has_seg = window.windows(4).any(|w| w == [0x18, 0x53, 0x80, 0x67]);
    if !has_webm || !has_seg {
        return Err("invalid WebM container: missing 'webm' DocType or Segment".to_string());
    }
    Ok(())
}

pub fn parse_cua_vod_range_header(raw: &str, total: usize) -> Option<(usize, usize)> {
    if total == 0 {
        return None;
    }
    let trimmed = raw.trim();
    let spec = trimmed
        .strip_prefix("bytes=")
        .or_else(|| trimmed.strip_prefix("BYTES="))?;
    let (start_str, end_str) = spec.split_once('-')?;
    if start_str.is_empty() && end_str.is_empty() {
        return None;
    }
    if start_str.is_empty() {
        let suffix: usize = end_str.parse().ok()?;
        if suffix == 0 {
            return None;
        }
        let clamped = suffix.min(MAX_CUA_VOD_STREAM_CHUNK_BYTES).min(total);
        return Some((total - clamped, total - 1));
    }
    let start: usize = start_str.parse().ok()?;
    if start >= total {
        return None;
    }
    if end_str.is_empty() {
        let end = (total - 1).min(start.saturating_add(MAX_CUA_VOD_STREAM_CHUNK_BYTES - 1));
        return Some((start, end));
    }
    let end: usize = end_str.parse().ok()?;
    if end < start {
        return None;
    }
    let clamped_end = end
        .min(total - 1)
        .min(start.saturating_add(MAX_CUA_VOD_STREAM_CHUNK_BYTES - 1));
    Some((start, clamped_end))
}

pub fn contains_raw_cua_vod_secret(bytes: &[u8]) -> bool {
    let text = String::from_utf8_lossy(bytes);
    let openai = ["sk", "-proj-"].concat();
    let anthropic = ["sk", "-ant-"].concat();
    let pem = ["-----BEGIN ", "PRIVATE KEY-----"].concat();
    if text.contains(&openai) || text.contains(&anthropic) || text.contains(&pem) {
        return true;
    }
    let aws = ["AK", "IA"].concat();
    if let Some(idx) = text.find(&aws) {
        let tail = &text[idx + 4..];
        if tail.len() >= 16
            && tail
                .bytes()
                .take(16)
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
        {
            return true;
        }
    }
    for prefix in ["ghp_", "gho_", "ghu_", "ghs_", "ghr_"] {
        if let Some(idx) = text.find(prefix) {
            let tail = &text[idx + prefix.len()..];
            if tail.len() >= 24 && tail.bytes().take(24).all(|b| b.is_ascii_alphanumeric()) {
                return true;
            }
        }
    }
    false
}

/// Bomb-guarded gzip decompression enforcing a strict `max_bytes` ceiling.
pub fn decompress_gzip_bounded(compressed: &[u8], max_bytes: usize) -> Result<Vec<u8>, String> {
    use flate2::read::GzDecoder;
    use std::io::Read;

    let mut decoder = GzDecoder::new(compressed).take(max_bytes as u64 + 1);
    let mut out = Vec::new();
    decoder
        .read_to_end(&mut out)
        .map_err(|e| format!("invalid gzip payload: {e}"))?;
    if out.is_empty() {
        return Err("gzip timeline decompressed to 0 bytes".to_string());
    }
    if out.len() > max_bytes {
        return Err(format!(
            "gzip timeline exceeded decompression ceiling ({max_bytes} bytes)"
        ));
    }
    Ok(out)
}
