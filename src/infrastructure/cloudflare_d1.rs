// [LAYER: INFRASTRUCTURE]
//! Cloudflare D1 REST API v4 client for serverless SQLite persistence & cold-start hydration
//! (ported from `GALXAI-NEW-main/src/infrastructure/cloudflare.rs` and hardened for MEOW/ACC).

use std::sync::OnceLock;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::domain::StudioError;

const CF_API_BASE: &str = "https://api.cloudflare.com/client/v4";

/// Cloudflare D1 REST API client with pooled HTTP keep-alive, timeouts, and redacted `Debug`.
#[derive(Clone)]
pub struct CloudflareD1Client {
    http: reqwest::Client,
    base_url: String,
    account_id: String,
    database_id: String,
    api_token: String,
    query_url: String,
}

#[derive(Serialize)]
struct D1QueryBody<'a> {
    sql: &'a str,
    params: &'a [serde_json::Value],
}

#[derive(Debug, Deserialize)]
struct D1ApiResponse {
    success: bool,
    #[serde(default)]
    errors: Vec<serde_json::Value>,
    #[serde(default)]
    result: Vec<D1QueryResult>,
}

#[derive(Debug, Deserialize)]
struct D1QueryResult {
    #[serde(default)]
    results: Vec<serde_json::Value>,
}

impl std::fmt::Debug for CloudflareD1Client {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CloudflareD1Client")
            .field("base_url", &self.base_url)
            .field("account_id", &self.account_id)
            .field("database_id", &self.database_id)
            .field("api_token", &"[REDACTED]")
            .finish()
    }
}

fn shared_d1_http_client() -> reqwest::Client {
    static CF_D1_HTTP: OnceLock<reqwest::Client> = OnceLock::new();
    CF_D1_HTTP
        .get_or_init(|| {
            reqwest::Client::builder()
                .connect_timeout(Duration::from_secs(5))
                .timeout(Duration::from_secs(15))
                .pool_idle_timeout(Duration::from_secs(60))
                .build()
                .unwrap_or_else(|_| reqwest::Client::new())
        })
        .clone()
}

impl CloudflareD1Client {
    pub fn new(
        account_id: impl Into<String>,
        database_id: impl Into<String>,
        api_token: impl Into<String>,
    ) -> Self {
        Self::with_base_url(CF_API_BASE, account_id, database_id, api_token)
    }

    pub fn with_base_url(
        base_url: impl Into<String>,
        account_id: impl Into<String>,
        database_id: impl Into<String>,
        api_token: impl Into<String>,
    ) -> Self {
        let base_url = base_url.into().trim_end_matches('/').to_string();
        let account_id = account_id.into();
        let database_id = database_id.into();
        let query_url = format!("{base_url}/accounts/{account_id}/d1/database/{database_id}/query");
        Self {
            http: shared_d1_http_client(),
            base_url,
            account_id,
            database_id,
            api_token: api_token.into(),
            query_url,
        }
    }

    /// Auto-configures a Cloudflare D1 client from environment variables when all credentials exist:
    /// - `CLOUDFLARE_ACCOUNT_ID`
    /// - `CLOUDFLARE_D1_DATABASE_ID` (or `MEOWACC_D1_DATABASE_ID`)
    /// - `CLOUDFLARE_API_TOKEN` (or `CLOUDFLARE_D1_API_TOKEN`)
    /// - Optional `CLOUDFLARE_API_BASE_URL` for local proxy / mock testing.
    pub fn from_env() -> Option<Self> {
        let account_id = std::env::var("CLOUDFLARE_ACCOUNT_ID")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())?;
        let database_id = std::env::var("CLOUDFLARE_D1_DATABASE_ID")
            .or_else(|_| std::env::var("MEOWACC_D1_DATABASE_ID"))
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())?;
        let api_token = std::env::var("CLOUDFLARE_D1_API_TOKEN")
            .or_else(|_| std::env::var("CLOUDFLARE_API_TOKEN"))
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())?;
        let base_url = std::env::var("CLOUDFLARE_API_BASE_URL")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| CF_API_BASE.to_string());
        Some(Self::with_base_url(
            base_url,
            account_id,
            database_id,
            api_token,
        ))
    }

    pub fn database_id(&self) -> &str {
        &self.database_id
    }

    pub async fn query(
        &self,
        sql: &str,
        params: Vec<serde_json::Value>,
    ) -> Result<Vec<serde_json::Value>, StudioError> {
        let resp = self
            .http
            .post(&self.query_url)
            .bearer_auth(&self.api_token)
            .json(&D1QueryBody {
                sql,
                params: &params,
            })
            .send()
            .await
            .map_err(|e| StudioError::StorageError(format!("Cloudflare D1 request failed: {e}")))?;

        let status = resp.status();
        let parsed: D1ApiResponse = resp
            .json()
            .await
            .map_err(|e| StudioError::StorageError(format!("Cloudflare D1 decode failed: {e}")))?;
        if !status.is_success() || !parsed.success {
            let err_detail = if parsed.errors.is_empty() {
                "unknown error".to_string()
            } else {
                serde_json::to_string(&parsed.errors).unwrap_or_else(|_| "d1_error".to_string())
            };
            return Err(StudioError::StorageError(format!(
                "Cloudflare D1 query error (HTTP {status}): {err_detail}"
            )));
        }
        Ok(parsed
            .result
            .into_iter()
            .next()
            .map(|r| r.results)
            .unwrap_or_default())
    }
}
