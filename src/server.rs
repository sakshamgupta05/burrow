//! Axum HTTP server: /publish, /queue, /health.

use axum::{
    extract::State,
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};
use lapin::types::FieldTable;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tracing::info;

use crate::amqp::{self, AmqpState};
use crate::config::Config;

#[derive(Debug, Deserialize)]
pub struct PublishRequest {
    pub exchange: String,
    #[serde(alias = "routingKey")]
    pub routing_key: String,
    /// JSON object or raw string
    pub payload: serde_json::Value,
    #[serde(default)]
    pub persistent: bool,
    pub headers: Option<serde_json::Map<String, serde_json::Value>>,
}

#[derive(Debug, Deserialize)]
pub struct QueueRequest {
    pub queue: String,
    pub payload: serde_json::Value,
    #[serde(default)]
    pub persistent: bool,
}

#[derive(Debug, Serialize)]
pub struct PublishResponse {
    pub ok: bool,
}

#[derive(Debug, Serialize)]
pub struct HealthResponse {
    pub ok: bool,
    pub amqp: bool,
}

#[derive(Debug, Serialize)]
pub struct ErrorResponse {
    pub error: String,
}

pub struct AppState {
    pub amqp: AmqpState,
    pub config: Config,
}

fn payload_to_bytes(value: &serde_json::Value) -> Vec<u8> {
    match value {
        serde_json::Value::String(s) => s.as_bytes().to_vec(),
        _ => serde_json::to_vec(value).unwrap_or_else(|_| b"{}".to_vec()),
    }
}

fn json_headers_to_field_table(
    map: Option<&serde_json::Map<String, serde_json::Value>>,
) -> Option<FieldTable> {
    let map = map?;
    if map.is_empty() {
        return None;
    }
    let mut ft = FieldTable::default();
    for (k, v) in map {
        let amqp_val = match v {
            serde_json::Value::String(s) => lapin::types::AMQPValue::LongString(s.clone().into()),
            serde_json::Value::Number(n) => {
                if let Some(i) = n.as_i64() {
                    lapin::types::AMQPValue::LongLongInt(i)
                } else if let Some(u) = n.as_u64() {
                    lapin::types::AMQPValue::LongLongInt(u as i64)
                } else {
                    continue;
                }
            }
            serde_json::Value::Bool(b) => lapin::types::AMQPValue::Boolean(*b),
            _ => continue,
        };
        ft.insert(k.as_str().into(), amqp_val);
    }
    Some(ft)
}

async fn handle_publish(
    State(state): State<Arc<AppState>>,
    Json(req): Json<PublishRequest>,
) -> Result<Json<PublishResponse>, (StatusCode, Json<ErrorResponse>)> {
    let payload = payload_to_bytes(&req.payload);
    info!(
        exchange = %req.exchange,
        routing_key = %req.routing_key,
        payload_size_bytes = payload.len(),
        "publish attempt"
    );

    let headers = json_headers_to_field_table(req.headers.as_ref());

    match amqp::publish(
        state.amqp.clone(),
        &state.config.amqp_url,
        &req.exchange,
        &req.routing_key,
        &payload,
        req.persistent,
        headers,
    )
    .await
    {
        Ok(()) => Ok(Json(PublishResponse { ok: true })),
        Err(_) => {
            info!("AMQP publish failed (unavailable or error)");
            Err((
                StatusCode::BAD_GATEWAY,
                Json(ErrorResponse {
                    error: "AMQP unavailable".to_string(),
                }),
            ))
        }
    }
}

async fn handle_queue(
    State(state): State<Arc<AppState>>,
    Json(req): Json<QueueRequest>,
) -> Result<Json<PublishResponse>, (StatusCode, Json<ErrorResponse>)> {
    let payload = payload_to_bytes(&req.payload);
    info!(
        queue = %req.queue,
        payload_size_bytes = payload.len(),
        "queue publish attempt"
    );

    match amqp::publish_to_queue(
        state.amqp.clone(),
        &state.config.amqp_url,
        &req.queue,
        &payload,
        req.persistent,
    )
    .await
    {
        Ok(()) => Ok(Json(PublishResponse { ok: true })),
        Err(_) => Err((
            StatusCode::BAD_GATEWAY,
            Json(ErrorResponse {
                error: "AMQP unavailable".to_string(),
            }),
        )),
    }
}

async fn handle_health(
    State(state): State<Arc<AppState>>,
) -> Result<Json<HealthResponse>, (StatusCode, Json<ErrorResponse>)> {
    let amqp_ok = amqp::is_connected(&state.amqp).await;
    if amqp_ok {
        Ok(Json(HealthResponse { ok: true, amqp: true }))
    } else {
        // Lazy connection: we haven't connected yet. Try to connect for health check.
        if amqp::ensure_connected(state.amqp.clone(), &state.config.amqp_url)
            .await
            .is_ok()
        {
            return Ok(Json(HealthResponse { ok: true, amqp: true }));
        }
        Err((
            StatusCode::BAD_GATEWAY,
            Json(ErrorResponse {
                error: "AMQP unavailable".to_string(),
            }),
        ))
    }
}

pub fn app(config: Config) -> Router {
    let state = Arc::new(AppState {
        amqp: amqp::new_amqp_state(),
        config,
    });
    Router::new()
        .route("/publish", post(handle_publish))
        .route("/queue", post(handle_queue))
        .route("/health", get(handle_health))
        .with_state(state)
}
