//! Every way a gateway request can fail, and the response each one produces.

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};

use crate::rules::MAX_THUMBNAIL_SOURCE_BYTES;

#[derive(Debug)]
pub enum GatewayError {
    /// A Spin variable is missing or invalid.
    Misconfigured(anyhow::Error),
    /// An upstream service couldn't be reached.
    Unreachable(String),
    /// The origin image is over the thumbnail source limit (declared length).
    SourceTooLarge(String),
    /// The resizer call failed: resizer down, or the streamed source hit the limit.
    ThumbnailFailed(String),
}

impl IntoResponse for GatewayError {
    fn into_response(self) -> Response {
        let mb = MAX_THUMBNAIL_SOURCE_BYTES / (1024 * 1024);
        let (status, message) = match self {
            Self::Misconfigured(e) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("gateway misconfigured: {e:#}"),
            ),
            Self::Unreachable(url) => (StatusCode::BAD_GATEWAY, format!("upstream unavailable: {url}")),
            Self::SourceTooLarge(url) => (
                StatusCode::BAD_GATEWAY,
                format!("thumbnail source is larger than {mb} MB: {url}"),
            ),
            Self::ThumbnailFailed(url) => (
                StatusCode::BAD_GATEWAY,
                format!("thumbnail failed: resizer unreachable or source larger than {mb} MB ({url})"),
            ),
        };
        (status, message).into_response()
    }
}
