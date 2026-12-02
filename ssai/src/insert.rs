//! Pure ad-insertion logic, kept free of Spin so it can be tested on the host.

use anyhow::{Context, Result};
use hls_m3u8::{MediaPlaylist, MediaSegment};
use rand::RngExt;
use rand::seq::IndexedRandom;

const AD_CATEGORIES: [&str; 2] = ["dog", "cat"];
const AD_FILE_NAMES: [&str; 2] = ["one", "two"];

/// Picks the ad manifest file to insert, such as `cat-one.m3u8`.
///
/// A known category (`cat`/`dog`) is honoured. Anything else, including no
/// category, picks one at random. The file within the category is always random.
pub fn choose_ad_manifest(category: Option<&str>, rng: &mut impl rand::Rng) -> String {
    let category = category
        .filter(|c| AD_CATEGORIES.contains(c))
        .unwrap_or_else(|| AD_CATEGORIES[rng.random_range(0..AD_CATEGORIES.len())]);
    let file = AD_FILE_NAMES.choose(rng).expect("non-empty file list");
    format!("{category}-{file}.m3u8")
}

/// Inserts every segment of `ad_m3u8` before video segment `position`.
///
/// Ad segment URIs are rewritten to `/ad/<uri>` so they are served from the
/// ad service's `/ad/...` route. Both ad boundaries get `#EXT-X-DISCONTINUITY`.
pub fn insert_ads(video_m3u8: &str, ad_m3u8: &str, position: usize) -> Result<String> {
    let mut video = MediaPlaylist::try_from(video_m3u8).context("parsing video manifest")?;
    let ad = MediaPlaylist::try_from(ad_m3u8).context("parsing ad manifest")?;

    let video_segments: Vec<_> = video.segments.values().cloned().collect();
    let split = position.min(video_segments.len());
    let (before, after) = video_segments.split_at(split);

    // The ad is a separate encode, so mark both boundaries with
    // EXT-X-DISCONTINUITY to tell players to reset their decoder.
    let ad_segments = ad.segments.values().enumerate().map(|(i, seg)| {
        MediaSegment::builder()
            .uri(format!("/ad/{}", seg.uri()))
            .duration(seg.duration.clone())
            .has_discontinuity(i == 0 && !before.is_empty())
            .build()
            .expect("uri and duration are set")
    });
    let resumed = after.iter().cloned().enumerate().map(|(i, mut seg)| {
        if i == 0 {
            seg.has_discontinuity = true;
        }
        seg
    });

    video.segments = before
        .iter()
        .cloned()
        .chain(ad_segments)
        .chain(resumed)
        .collect();

    Ok(video.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIDEO: &str = include_str!("../../ssai-akaverse/assets/videos/video-one.m3u8");
    const AD: &str = include_str!("../ad-videos/cat-one.m3u8");

    #[test]
    fn inserts_after_first_segment() {
        let out = insert_ads(VIDEO, AD, 1).unwrap();
        let uris: Vec<_> = out
            .lines()
            .filter(|l| !l.starts_with('#') && !l.is_empty())
            .collect();
        assert_eq!(
            uris,
            [
                "video-one0.ts", "/ad/cat-one0.ts", "/ad/cat-one1.ts", "/ad/cat-one2.ts",
                "video-one1.ts", "video-one2.ts", "video-one3.ts", "video-one4.ts"
            ]
        );
        assert!(out.contains("#EXT-X-ENDLIST"));
    }

    #[test]
    fn output_reparses() {
        let out = insert_ads(VIDEO, AD, 1).unwrap();
        assert!(hls_m3u8::MediaPlaylist::try_from(out.as_str()).is_ok());
    }

    #[test]
    fn rejects_garbage_video() {
        assert!(insert_ads("not a playlist", AD, 1).is_err());
    }

    #[test]
    fn choose_respects_valid_category() {
        let mut r = rand::rng();
        for _ in 0..20 {
            let f = choose_ad_manifest(Some("dog"), &mut r);
            assert!(f == "dog-one.m3u8" || f == "dog-two.m3u8");
        }
    }

    #[test]
    fn choose_falls_back_on_unknown() {
        let mut r = rand::rng();
        let f = choose_ad_manifest(Some("hamster"), &mut r);
        assert!(["cat-one.m3u8", "cat-two.m3u8", "dog-one.m3u8", "dog-two.m3u8"].contains(&f.as_str()));
    }

    #[test]
    fn marks_ad_boundaries_with_discontinuity() {
        let out = insert_ads(VIDEO, AD, 1).unwrap();
        let lines: Vec<_> = out.lines().collect();
        let uri_after = |i: usize| lines[i + 1..].iter().find(|l| !l.starts_with('#')).copied();
        let marks: Vec<_> = lines
            .iter()
            .enumerate()
            .filter(|(_, l)| **l == "#EXT-X-DISCONTINUITY")
            .map(|(i, _)| uri_after(i))
            .collect();
        assert_eq!(marks, [Some("/ad/cat-one0.ts"), Some("video-one1.ts")]);
    }

    #[test]
    fn no_trailing_discontinuity_when_ads_go_last() {
        let out = insert_ads(VIDEO, AD, 99).unwrap();
        assert_eq!(out.matches("#EXT-X-DISCONTINUITY").count(), 1);
    }
}
