//! Pure gateway rules: pet selection, URL building, limits and header lists.
//! Kept free of Spin and axum so they can be unit-tested on the host.

/// Which ads to stitch in. Cat is the default, and the fallback for anything unknown.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Pet {
    #[default]
    Cat,
    Dog,
}

impl Pet {
    /// Parses `cat`/`dog`, ignoring case and surrounding whitespace.
    pub fn from_name(name: &str) -> Option<Pet> {
        match name.trim().to_ascii_lowercase().as_str() {
            "cat" => Some(Pet::Cat),
            "dog" => Some(Pet::Dog),
            _ => None,
        }
    }

    /// Like [`Pet::from_name`], but falls back to [`Pet::default`] (cat).
    pub fn from_name_or_default(name: &str) -> Pet {
        Pet::from_name(name).unwrap_or_default()
    }

    /// The value the ad service expects in its `pet` header.
    pub fn as_str(self) -> &'static str {
        match self {
            Pet::Cat => "cat",
            Pet::Dog => "dog",
        }
    }
}

/// Picks the pet: the first valid value of the `pet` header, then the `?pet=`
/// query param. Unknown or missing values fall through to `default_pet`.
pub fn select_pet(header: Option<&str>, query: Option<&str>, default_pet: Pet) -> Pet {
    let from_query = query.and_then(|q| {
        url::form_urlencoded::parse(q.as_bytes())
            .find(|(k, _)| k == "pet")
            .map(|(_, v)| v.into_owned())
    });
    header
        .and_then(Pet::from_name)
        .or_else(|| from_query.as_deref().and_then(Pet::from_name))
        .unwrap_or(default_pet)
}

/// Joins a base URL and a path (with optional query) with exactly one `/`.
pub fn join_url(base: &str, path_and_query: &str) -> String {
    format!(
        "{}/{}",
        base.trim_end_matches('/'),
        path_and_query.trim_start_matches('/')
    )
}

/// URL for the resizer, carrying the target dimensions as query params.
pub fn resizer_request_url(base: &str, width: u32, height: u32) -> String {
    join_url(base, &format!("/?width={width}&height={height}"))
}

/// Whether an origin response should be transformed (ads/resize). Only 2xx is.
pub fn should_transform(origin_status: u16) -> bool {
    (200..300).contains(&origin_status)
}

/// Whether to serve the ad service's manifest. `None` means the call failed outright.
pub fn use_ad_manifest(ad_status: Option<u16>) -> bool {
    ad_status.is_some_and(should_transform)
}

/// Content-type to use when upstream sends none. The static file server
/// serves `index.html` for directory paths without a content-type.
pub fn fallback_content_type(path: &str) -> Option<&'static str> {
    path.ends_with('/').then_some("text/html; charset=utf-8")
}

/// Request headers passed on to upstream when proxying.
pub const FORWARD_REQUEST_HEADERS: [&str; 3] = ["range", "if-none-match", "if-modified-since"];

/// Response headers passed back to the browser when proxying.
pub const FORWARD_RESPONSE_HEADERS: [&str; 7] = [
    "content-type",
    "content-length",
    "cache-control",
    "etag",
    "last-modified",
    "accept-ranges",
    "content-range",
];

/// Largest thumbnail source image the gateway will pass to the resizer.
pub const MAX_THUMBNAIL_SOURCE_BYTES: usize = 10 * 1024 * 1024;

/// Whether a declared `content-length` is over the thumbnail source limit.
/// A missing or unparseable length isn't rejected here; the streaming limit
/// still applies while the body is forwarded.
pub fn source_too_large(content_length: Option<&str>) -> bool {
    content_length
        .and_then(|v| v.trim().parse::<usize>().ok())
        .is_some_and(|len| len > MAX_THUMBNAIL_SOURCE_BYTES)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn select_pet_precedence() {
        assert_eq!(select_pet(Some("dog"), Some("pet=cat"), Pet::Cat), Pet::Dog);
        assert_eq!(select_pet(None, Some("a=1&pet=cat"), Pet::Dog), Pet::Cat);
        assert_eq!(select_pet(Some(""), None, Pet::Dog), Pet::Dog);
        assert_eq!(select_pet(None, None, Pet::default()), Pet::Cat);
    }

    #[test]
    fn select_pet_normalizes() {
        assert_eq!(select_pet(Some(" Cat "), None, Pet::Dog), Pet::Cat);
        assert_eq!(select_pet(Some("DOG"), None, Pet::Cat), Pet::Dog);
    }

    #[test]
    fn join_url_handles_slashes() {
        assert_eq!(join_url("http://h:1", "/videos/a.m3u8"), "http://h:1/videos/a.m3u8");
        assert_eq!(join_url("http://h:1/", "/videos/a.m3u8"), "http://h:1/videos/a.m3u8");
        assert_eq!(join_url("http://h:1", "x?y=1"), "http://h:1/x?y=1");
    }

    #[test]
    fn resizer_url_has_dims() {
        assert_eq!(resizer_request_url("http://h:3", 480, 380), "http://h:3/?width=480&height=380");
    }

    #[test]
    fn upstream_error_passthrough_decision() {
        assert!(should_transform(200));
        assert!(!should_transform(404));
        assert!(!should_transform(500));
    }

    #[test]
    fn ad_failure_falls_back() {
        assert!(use_ad_manifest(Some(200)));
        assert!(!use_ad_manifest(Some(503)));
        assert!(!use_ad_manifest(None));
    }

    #[test]
    fn select_pet_skips_unknown_values() {
        assert_eq!(select_pet(None, Some("pet=c%0At"), Pet::Dog), Pet::Dog);
        assert_eq!(select_pet(Some("c\u{7f}t"), None, Pet::Dog), Pet::Dog);
        assert_eq!(select_pet(Some("hamster"), Some("pet=dog"), Pet::Cat), Pet::Dog);
    }

    #[test]
    fn pet_defaults_to_cat() {
        assert_eq!(Pet::default(), Pet::Cat);
        assert_eq!(Pet::from_name("dog"), Some(Pet::Dog));
        assert_eq!(Pet::from_name("hamster"), None);
        assert_eq!(Pet::from_name_or_default(""), Pet::Cat);
        assert_eq!(Pet::from_name_or_default("hamster"), Pet::Cat);
        assert_eq!(Pet::from_name_or_default(" Dog "), Pet::Dog);
        assert_eq!((Pet::Cat.as_str(), Pet::Dog.as_str()), ("cat", "dog"));
    }

    #[test]
    fn html_fallback_for_directory_paths() {
        assert_eq!(fallback_content_type("/"), Some("text/html; charset=utf-8"));
        assert_eq!(fallback_content_type("/docs/"), Some("text/html; charset=utf-8"));
        assert_eq!(fallback_content_type("/app.js"), None);
    }

    #[test]
    fn forwards_caching_and_range_headers() {
        for h in ["range", "if-none-match", "if-modified-since"] {
            assert!(FORWARD_REQUEST_HEADERS.contains(&h), "{h}");
        }
        for h in ["content-type", "cache-control", "etag", "last-modified", "accept-ranges", "content-range"] {
            assert!(FORWARD_RESPONSE_HEADERS.contains(&h), "{h}");
        }
    }

    #[test]
    fn thumbnail_source_limit() {
        assert_eq!(MAX_THUMBNAIL_SOURCE_BYTES, 10 * 1024 * 1024);
        assert!(!source_too_large(None));
        assert!(!source_too_large(Some("1365997")));
        assert!(!source_too_large(Some("10485760")));
        assert!(source_too_large(Some("10485761")));
        assert!(!source_too_large(Some("garbage")));
    }
}
