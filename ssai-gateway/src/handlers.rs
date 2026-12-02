//! One handler per job. `lib.rs` maps routes to these.

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, Uri, header};
use axum::response::Response;
use http_body_util::Limited;
use spin_sdk::http::{FullBody, Request};

use crate::config::{Config, ThumbnailSize};
use crate::error::GatewayError;
use crate::rules::{self, Pet};
use crate::upstream::{self, Fetched};

const HLS_CONTENT_TYPE: &str = "application/vnd.apple.mpegurl";

type AppState = State<Arc<Config>>;

/// `GET /videos/{file}`: manifests get ads inserted, segments are proxied.
pub async fn video(
    State(config): AppState,
    Path(file): Path<String>,
    headers: HeaderMap,
    uri: Uri,
) -> Result<Response, GatewayError> {
    if !is_manifest(&file) {
        return origin(State(config), Method::GET, uri, headers).await;
    }
    let pet = rules::select_pet(
        headers.get(rules::PET_HEADER).and_then(|v| v.to_str().ok()),
        config.default_pet,
    );
    manifest_with_ads(&config, path_and_query(&uri), pet).await
}

/// `HEAD /videos/{file}`: answered by origin, without inserting ads.
pub async fn video_head(
    State(config): AppState,
    Path(file): Path<String>,
    headers: HeaderMap,
    uri: Uri,
) -> Result<Response, GatewayError> {
    let mut reply = origin(State(config), Method::HEAD, uri, headers).await?;
    if is_manifest(&file) && reply.status().is_success() {
        // Match what a GET on the manifest reports.
        reply.headers_mut().insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static(HLS_CONTENT_TYPE),
        );
    }
    Ok(reply)
}

/// `GET /thumbnails/*`: streams the origin image into the resizer.
///
/// The image is never buffered in the gateway, and sources over
/// `MAX_THUMBNAIL_SOURCE_BYTES` are refused.
pub async fn thumbnail(State(config): AppState, uri: Uri) -> Result<Response, GatewayError> {
    let size = ThumbnailSize::load()
        .await
        .map_err(GatewayError::Misconfigured)?;
    let origin_url = rules::join_url(&config.origin_url, path_and_query(&uri));

    let (parts, image) = upstream::get_streaming(&origin_url).await?.into_parts();
    let content_type = upstream::content_type_of(&parts.headers);

    if !rules::should_transform(parts.status.as_u16()) {
        return Ok(upstream::respond(
            parts.status,
            content_type.as_deref(),
            axum::body::Body::new(image),
        ));
    }
    let declared_length = parts
        .headers
        .get(header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok());
    if rules::source_too_large(declared_length) {
        return Err(GatewayError::SourceTooLarge(origin_url));
    }

    let resize_url = rules::resizer_request_url(&config.resizer_url, size.width, size.height);
    let mut resize = Request::post(&resize_url);
    if let Some(ct) = &content_type {
        resize = resize.header(header::CONTENT_TYPE, ct);
    }
    // Origins that don't declare a length are still capped while streaming:
    // the body errors once it passes the limit, which fails the resizer call.
    let resize = resize
        .body(Limited::new(image, rules::MAX_THUMBNAIL_SOURCE_BYTES))
        .expect("valid resizer request");

    let Fetched {
        status,
        content_type,
        body,
    } = upstream::fetch(resize)
        .await
        .ok_or(GatewayError::ThumbnailFailed(origin_url))?;
    Ok(upstream::respond(status, content_type.as_deref(), body))
}

/// `GET`/`HEAD /ad/*`: ad segments, served by the ad service.
pub async fn ad_segment(
    State(config): AppState,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
) -> Result<Response, GatewayError> {
    let url = rules::join_url(&config.ad_service_url, uri.path());
    upstream::proxy(method, &url, uri.path(), &headers).await
}

/// Everything else: the frontend, video segments, HEAD on thumbnails.
pub async fn origin(
    State(config): AppState,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
) -> Result<Response, GatewayError> {
    let url = rules::join_url(&config.origin_url, path_and_query(&uri));
    upstream::proxy(method, &url, uri.path(), &headers).await
}

/// Fetches the manifest from origin and asks the ad service to insert ads.
/// If the ad service fails, the original manifest is served without ads.
async fn manifest_with_ads(
    config: &Config,
    path_and_query: &str,
    pet: Pet,
) -> Result<Response, GatewayError> {
    let origin_url = rules::join_url(&config.origin_url, path_and_query);
    let original = upstream::fetch(upstream::get_request(&origin_url))
        .await
        .ok_or_else(|| GatewayError::Unreachable(origin_url.clone()))?;
    if !rules::should_transform(original.status.as_u16()) {
        return Ok(upstream::respond(
            original.status,
            original.content_type.as_deref(),
            original.body,
        ));
    }

    let ad_url = rules::join_url(&config.ad_service_url, "/");
    let insert = Request::post(&ad_url)
        .header("X-PET", pet.as_str())
        .header("X-POS", config.insert_ad_position)
        .body(FullBody::new(original.body.clone()))
        .expect("valid ad service request");

    let manifest = match upstream::fetch(insert).await {
        Some(with_ads) if rules::use_ad_manifest(Some(with_ads.status.as_u16())) => with_ads.body,
        Some(failed) => {
            eprintln!(
                "ad service returned {}; serving manifest without ads",
                failed.status
            );
            original.body
        }
        None => {
            eprintln!("ad service unreachable at {ad_url}; serving manifest without ads");
            original.body
        }
    };
    let mut reply = upstream::respond(StatusCode::OK, Some(HLS_CONTENT_TYPE), manifest);
    // The ads depend on the `X-Pet` request header, so caches must key on it.
    reply
        .headers_mut()
        .insert(header::VARY, HeaderValue::from_static(rules::PET_HEADER));
    Ok(reply)
}

fn is_manifest(file: &str) -> bool {
    file.ends_with(".m3u8")
}

fn path_and_query(uri: &Uri) -> &str {
    uri.path_and_query().map_or(uri.path(), |pq| pq.as_str())
}
