//! SSAI ad service: inserts ad segments into a POSTed HLS media playlist.
//!
//! The `X-PET` request header (`cat`/`dog`) picks the ad category; anything else
//! picks at random. `X-POS` sets after which video segment the ad goes (default
//! `1`). Ad segments are served by the `/ad/...` file server route.

mod insert;

use spin_sdk::http::body::IncomingBodyExt;
use spin_sdk::http::{IntoResponse, Method, Request, Response, StatusCode};
use spin_sdk::http_service;

#[http_service]
async fn handle_ssai(req: Request) -> anyhow::Result<impl IntoResponse> {
    if req.method() != Method::POST {
        return Ok(Response::builder()
            .status(StatusCode::METHOD_NOT_ALLOWED)
            .header("content-type", "text/plain")
            .body("Method Not Allowed".to_owned())?);
    }

    let pet = req
        .headers()
        .get("X-PET")
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    // Missing or invalid `X-POS` values fall back to inserting after segment 1.
    let position: usize = req
        .headers()
        .get("X-POS")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(1);

    let body = req.into_body().bytes().await?;
    let video_manifest = String::from_utf8(body.to_vec())?;

    let ad_file = insert::choose_ad_manifest(pet.as_deref(), &mut rand::rng());
    let ad_manifest = std::fs::read_to_string(&ad_file)?;

    let out = match insert::insert_ads(&video_manifest, &ad_manifest, position) {
        Ok(out) => {
            println!("inserted {ad_file}");
            out
        }
        // If we cannot parse the video manifest, hand back what we were sent.
        Err(e) => {
            println!("error inserting ads: {e:#}; returning manifest unchanged");
            video_manifest
        }
    };

    Ok(Response::builder()
        .status(StatusCode::OK)
        .header("content-type", "application/vnd.apple.mpegurl")
        .body(out)?)
}
