//! SSAI gateway: the demo's single front door.
//!
//! The router below is the whole request map. Manifests get ads inserted,
//! thumbnails get resized, ad segments come from the ad service, and
//! everything else is proxied to origin.

mod config;
mod error;
mod handlers;
mod rules;
mod upstream;

use std::sync::Arc;

use axum::Router;
use axum::extract::Request as AxumRequest;
use axum::middleware::{self, Next};
use axum::response::{IntoResponse as _, Response};
use axum::routing::get;
use spin_sdk::http::{IntoResponse, Request};
use spin_sdk::http_service;
use tower_service::Service;

use config::Config;
use error::GatewayError;
use handlers::{ad_segment, origin, thumbnail, video, video_head};

#[http_service]
async fn handle(req: Request) -> impl IntoResponse {
    let config = match Config::load().await {
        Ok(config) => Arc::new(config),
        Err(e) => return GatewayError::Misconfigured(e).into_response(),
    };

    // HEAD gets its own handlers so it stays a cheap proxy: axum would
    // otherwise answer HEAD by running the (expensive) GET handler.
    let mut router = Router::new()
        .route("/videos/{file}", get(video).head(video_head))
        .route("/thumbnails/{*path}", get(thumbnail).head(origin))
        .route("/ad/{*path}", get(ad_segment).head(ad_segment))
        .route("/", get(origin).head(origin))
        .route("/{*path}", get(origin).head(origin))
        .layer(middleware::from_fn(log_request))
        .with_state(config);

    match router.call(req).await {
        Ok(response) => response,
        Err(never) => match never {},
    }
}

async fn log_request(req: AxumRequest, next: Next) -> Response {
    let (method, path) = (req.method().clone(), req.uri().path().to_owned());
    let response = next.run(req).await;
    println!("{method} {path} status={}", response.status().as_u16());
    response
}
