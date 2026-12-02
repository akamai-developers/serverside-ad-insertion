//! Outgoing requests to origin, the ad service and the resizer.

use axum::body::Body;
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::response::Response;
use bytes::Bytes;
use spin_sdk::http::body::IncomingBodyExt;
use spin_sdk::http::{EmptyBody, IntoRequest, Request, send};

use crate::error::GatewayError;
use crate::rules;

/// A fully buffered upstream response. Only used for small bodies (manifests)
/// and for the resizer's output.
pub struct Fetched {
    pub status: StatusCode,
    pub content_type: Option<String>,
    pub body: Bytes,
}

/// Proxies a request to `url` and streams the upstream response back.
///
/// Forwards the caching/range request headers and the matching response
/// headers. `path` is used for the HTML content-type fallback.
pub async fn proxy(
    method: Method,
    url: &str,
    path: &str,
    headers: &HeaderMap,
) -> Result<Response, GatewayError> {
    let mut builder = Request::builder().method(method).uri(url);
    for name in rules::FORWARD_REQUEST_HEADERS {
        if let Some(v) = headers.get(name) {
            builder = builder.header(name, v.clone());
        }
    }
    let req = builder.body(EmptyBody::new()).expect("valid proxy request");

    let upstream = send(req).await.map_err(|e| unreachable(url, e))?;
    let (parts, body) = upstream.into_parts();

    let mut out = Response::new(Body::new(body));
    *out.status_mut() = parts.status;
    for name in rules::FORWARD_RESPONSE_HEADERS {
        if let Some(v) = parts.headers.get(name) {
            out.headers_mut().insert(name, v.clone());
        }
    }
    if !out.headers().contains_key(header::CONTENT_TYPE) {
        if let Some(ct) = rules::fallback_content_type(path) {
            out.headers_mut()
                .insert(header::CONTENT_TYPE, HeaderValue::from_static(ct));
        }
    }
    Ok(out)
}

/// Sends a GET to `url` and returns the response with its body still streaming.
pub async fn get_streaming(url: &str) -> Result<spin_sdk::http::Response, GatewayError> {
    send(get_request(url)).await.map_err(|e| unreachable(url, e))
}

/// Sends a request and buffers the whole response.
///
/// Errors are logged and returned as `None`; callers decide what failure means.
pub async fn fetch<B>(req: Request<B>) -> Option<Fetched>
where
    Request<B>: IntoRequest,
{
    let url = req.uri().to_string();
    let resp = send(req)
        .await
        .map_err(|e| eprintln!("upstream error for {url}: {e:?}"))
        .ok()?;
    let status = resp.status();
    let content_type = content_type_of(resp.headers());
    let body = resp
        .into_body()
        .bytes()
        .await
        .map_err(|e| eprintln!("failed reading body from {url}: {e:?}"))
        .ok()?;
    Some(Fetched { status, content_type, body })
}

pub fn get_request(url: &str) -> Request<EmptyBody> {
    Request::get(url)
        .body(EmptyBody::new())
        .expect("valid GET request")
}

pub fn content_type_of(headers: &HeaderMap) -> Option<String> {
    headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned)
}

/// Builds a response with an optional content-type.
pub fn respond(status: StatusCode, content_type: Option<&str>, body: impl Into<Body>) -> Response {
    let mut out = Response::new(body.into());
    *out.status_mut() = status;
    if let Some(ct) = content_type.and_then(|ct| HeaderValue::from_str(ct).ok()) {
        out.headers_mut().insert(header::CONTENT_TYPE, ct);
    }
    out
}

fn unreachable(url: &str, e: impl std::fmt::Debug) -> GatewayError {
    eprintln!("upstream error for {url}: {e:?}");
    GatewayError::Unreachable(url.to_owned())
}
