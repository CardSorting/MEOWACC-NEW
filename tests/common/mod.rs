// [LAYER: UI]
//! Shared test fixtures and HTTP helpers for MEOW/ACC integration tests.

#![allow(dead_code)]

pub mod creditwatch_fixtures;
pub mod telemetry_fixtures;

use http_body_util::BodyExt;
use serde_json::Value;

pub async fn body_json(resp: axum::response::Response) -> Value {
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
}
