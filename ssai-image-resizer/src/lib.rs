//! Image resizer: POST an image, get a JPEG back.
//!
//! `?width=W&height=H` (both 1..=4000) resizes to exactly W×H. Without them the
//! image is only re-encoded. Inputs larger than 4000px on a side are rejected.

mod resize;

use resize::ResizeError;
use spin_sdk::http::body::IncomingBodyExt;
use spin_sdk::http::{FullBody, Method, Request, Response, StatusCode};
use spin_sdk::http_service;

type Reply = Response<FullBody<bytes::Bytes>>;

#[http_service]
async fn handle(req: Request) -> anyhow::Result<Reply> {
    if req.method() != Method::POST {
        return reply(StatusCode::METHOD_NOT_ALLOWED, "text/plain", "Method Not Allowed");
    }
    let dims = match resize::parse_dimensions(req.uri().query()) {
        Ok(d) => d,
        Err(msg) => return reply(StatusCode::BAD_REQUEST, "text/plain", msg),
    };
    let body = req.into_body().bytes().await?;

    match resize::resize_to_jpeg(&body, dims) {
        Ok(jpeg) => reply(StatusCode::OK, "image/jpeg", jpeg),
        Err(ResizeError::TooLarge) => reply(
            StatusCode::PAYLOAD_TOO_LARGE,
            "text/plain",
            format!("image is larger than {}px on a side", resize::MAX_DIMENSION),
        ),
        Err(ResizeError::Decode(e)) => reply(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "text/plain",
            format!("not a supported image (JPEG, PNG, WebP, GIF): {e}"),
        ),
    }
}

fn reply(status: StatusCode, content_type: &str, body: impl Into<bytes::Bytes>) -> anyhow::Result<Reply> {
    Ok(Response::builder()
        .status(status)
        .header("content-type", content_type)
        .body(FullBody::new(body.into()))?)
}
