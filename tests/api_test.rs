//! Integration tests for HTTP API. Use BURROW_AMQP_URL=amqp://invalid:5672 for "AMQP down" tests.

use axum::body::Body;
use axum::http::{Request, StatusCode};
use burrow::config::Config;
use burrow::server;
use http_body_util::BodyExt;
use tower::ServiceExt;

fn config_with_amqp(amqp_url: &str) -> Config {
    let mut c = Config::from_env();
    c.amqp_url = amqp_url.to_string();
    c
}

#[tokio::test]
async fn post_publish_when_amqp_down_returns_502() {
    // Point to invalid host so connection fails
    let config = config_with_amqp("amqp://127.0.0.1:1/%2f");
    let app = server::app(config);

    let body = r#"{"exchange":"e","routingKey":"r","payload":{"a":1}}"#;
    let req = Request::builder()
        .method("POST")
        .uri("/publish")
        .header("content-type", "application/json")
        .body(Body::from(body))
        .unwrap();

    let response = app.oneshot(req).await.unwrap();
    assert_eq!(response.status(), StatusCode::BAD_GATEWAY);
    let body = response
        .into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes();
    let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(json.get("error").and_then(|v| v.as_str()), Some("AMQP unavailable"));
}

#[tokio::test]
async fn post_queue_when_amqp_down_returns_502() {
    let config = config_with_amqp("amqp://127.0.0.1:1/%2f");
    let app = server::app(config);

    let body = r#"{"queue":"q","payload":"hello"}"#;
    let req = Request::builder()
        .method("POST")
        .uri("/queue")
        .header("content-type", "application/json")
        .body(Body::from(body))
        .unwrap();

    let response = app.oneshot(req).await.unwrap();
    assert_eq!(response.status(), StatusCode::BAD_GATEWAY);
    let body = response
        .into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes();
    let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(json.get("error").and_then(|v| v.as_str()), Some("AMQP unavailable"));
}

#[tokio::test]
async fn get_health_when_amqp_down_returns_502() {
    let config = config_with_amqp("amqp://127.0.0.1:1/%2f");
    let app = server::app(config);

    let req = Request::builder()
        .method("GET")
        .uri("/health")
        .body(Body::empty())
        .unwrap();

    let response = app.oneshot(req).await.unwrap();
    assert_eq!(response.status(), StatusCode::BAD_GATEWAY);
    let body = response
        .into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes();
    let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(json.get("error").and_then(|v| v.as_str()), Some("AMQP unavailable"));
}

#[tokio::test]
async fn post_publish_accepts_payload_as_json_object() {
    let config = config_with_amqp("amqp://127.0.0.1:1/%2f");
    let app = server::app(config);

    let body = r#"{"exchange":"e","routingKey":"r","payload":{"key":"value"}}"#;
    let req = Request::builder()
        .method("POST")
        .uri("/publish")
        .header("content-type", "application/json")
        .body(Body::from(body))
        .unwrap();

    let response = app.oneshot(req).await.unwrap();
    // AMQP is down so we get 502, but the request was accepted (no 400)
    assert_eq!(response.status(), StatusCode::BAD_GATEWAY);
}

#[tokio::test]
async fn post_publish_accepts_payload_as_raw_string() {
    let config = config_with_amqp("amqp://127.0.0.1:1/%2f");
    let app = server::app(config);

    let body = r#"{"exchange":"e","routingKey":"r","payload":"raw string"}"#;
    let req = Request::builder()
        .method("POST")
        .uri("/publish")
        .header("content-type", "application/json")
        .body(Body::from(body))
        .unwrap();

    let response = app.oneshot(req).await.unwrap();
    assert_eq!(response.status(), StatusCode::BAD_GATEWAY);
}

// --- Tests that require RabbitMQ (run with: cargo test -- --ignored) ---

#[tokio::test]
// #[ignore = "requires RabbitMQ at BURROW_AMQP_URL (default localhost:5672)"]
async fn post_publish_with_valid_payload_returns_200_when_amqp_up() {
    let config = config_with_amqp(
        &std::env::var("BURROW_AMQP_URL").unwrap_or_else(|_| "amqp://guest:guest@localhost:5672/%2f".into()),
    );
    let app = server::app(config);

    let body = r#"{"exchange":"","routingKey":"test.burrow.queue","payload":{"test":true}}"#;
    let req = Request::builder()
        .method("POST")
        .uri("/publish")
        .header("content-type", "application/json")
        .body(Body::from(body))
        .unwrap();

    let response = app.oneshot(req).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body = response.into_body().collect().await.unwrap().to_bytes();
    let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(json.get("ok").and_then(|v| v.as_bool()), Some(true));
}

#[tokio::test]
// #[ignore = "requires RabbitMQ at BURROW_AMQP_URL"]
async fn post_queue_with_valid_payload_returns_200_when_amqp_up() {
    let config = config_with_amqp(
        &std::env::var("BURROW_AMQP_URL").unwrap_or_else(|_| "amqp://guest:guest@localhost:5672/%2f".into()),
    );
    let app = server::app(config);

    let body = r#"{"queue":"test.burrow.queue","payload":"hello"}"#;
    let req = Request::builder()
        .method("POST")
        .uri("/queue")
        .header("content-type", "application/json")
        .body(Body::from(body))
        .unwrap();

    let response = app.oneshot(req).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body = response.into_body().collect().await.unwrap().to_bytes();
    let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(json.get("ok").and_then(|v| v.as_bool()), Some(true));
}

#[tokio::test]
// #[ignore = "requires RabbitMQ at BURROW_AMQP_URL"]
async fn get_health_when_amqp_connected_returns_200_ok_amqp_true() {
    let config = config_with_amqp(
        &std::env::var("BURROW_AMQP_URL").unwrap_or_else(|_| "amqp://guest:guest@localhost:5672/%2f".into()),
    );
    let app = server::app(config);

    let req = Request::builder()
        .method("GET")
        .uri("/health")
        .body(Body::empty())
        .unwrap();

    let response = app.oneshot(req).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body = response.into_body().collect().await.unwrap().to_bytes();
    let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(json.get("ok").and_then(|v| v.as_bool()), Some(true));
    assert_eq!(json.get("amqp").and_then(|v| v.as_bool()), Some(true));
}
