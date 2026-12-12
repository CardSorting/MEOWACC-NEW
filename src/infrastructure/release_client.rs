// [LAYER: INFRASTRUCTURE]
//! Upstream release manifest HTTP client and deterministic mock client for testing.

use std::time::Duration;

use crate::domain::{IUpstreamReleaseClient, ReleaseBoxFuture, StudioError};

pub const DEFAULT_HEAV3NS_CODE_MANIFEST_URL: &str = "https://releases.heav3ns.com/latest.json";

#[derive(Debug, Clone)]
pub struct UpstreamReleaseClient {
    http: reqwest::Client,
    heav3ns_code_url: String,
}

impl Default for UpstreamReleaseClient {
    fn default() -> Self {
        Self::new(DEFAULT_HEAV3NS_CODE_MANIFEST_URL.to_string())
    }
}

impl UpstreamReleaseClient {
    pub fn new(heav3ns_code_url: String) -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(6))
            .user_agent("meowacc-studio/0.1")
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self {
            http,
            heav3ns_code_url,
        }
    }
}

impl IUpstreamReleaseClient for UpstreamReleaseClient {
    fn fetch_latest_manifest(&self, slug: &str) -> ReleaseBoxFuture<'_, serde_json::Value> {
        let slug = slug.to_string();
        Box::pin(async move {
            let url = match slug.as_str() {
                "heav3ns-code" => self.heav3ns_code_url.as_str(),
                other => {
                    return Err(StudioError::NotFound(format!(
                        "no upstream manifest configured for '{other}'"
                    )))
                }
            };
            let resp = self
                .http
                .get(url)
                .header(reqwest::header::ACCEPT, "application/json")
                .send()
                .await
                .map_err(|e| StudioError::UpstreamError(format!("request failed: {e}")))?;
            if !resp.status().is_success() {
                return Err(StudioError::UpstreamError(format!(
                    "upstream returned HTTP {}",
                    resp.status()
                )));
            }
            resp.json::<serde_json::Value>()
                .await
                .map_err(|e| StudioError::UpstreamError(format!("invalid json manifest: {e}")))
        })
    }
}

/// Deterministic offline client for unit/integration tests and `--mock` local mode.
#[derive(Debug, Clone)]
pub struct MockReleaseClient {
    response: Result<serde_json::Value, StudioError>,
}

impl MockReleaseClient {
    pub fn with_manifest(manifest: serde_json::Value) -> Self {
        Self {
            response: Ok(manifest),
        }
    }

    pub fn failing(reason: impl Into<String>) -> Self {
        Self {
            response: Err(StudioError::UpstreamError(reason.into())),
        }
    }
}

impl IUpstreamReleaseClient for MockReleaseClient {
    fn fetch_latest_manifest(&self, slug: &str) -> ReleaseBoxFuture<'_, serde_json::Value> {
        let slug = slug.to_string();
        let res = self.response.clone();
        Box::pin(async move {
            if slug != "heav3ns-code" {
                return Err(StudioError::NotFound(format!(
                    "no upstream manifest configured for '{slug}'"
                )));
            }
            res
        })
    }
}
