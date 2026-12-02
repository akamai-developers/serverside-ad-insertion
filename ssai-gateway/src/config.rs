use anyhow::{Context, Result};

use crate::rules::Pet;

/// Largest thumbnail side the resizer accepts.
pub const MAX_THUMBNAIL_DIMENSION: u32 = 4000;
const DEFAULT_AD_INSERTION_POS: usize = 1;
const CONFIG_KEYS: [&str; 5] = [
    "origin_url",
    "ad_service_url",
    "resizer_url",
    "default_pet",
    "insert_ad_position",
];
const THUMBNAIL_KEYS: [&str; 2] = ["thumbnail_width", "thumbnail_height"];

/// Gateway configuration needed by every route, sourced from Spin variables.
#[derive(Debug)]
pub struct Config {
    pub origin_url: String,
    pub ad_service_url: String,
    pub resizer_url: String,
    /// Pet used when a request doesn't choose one. Falls back to cat.
    pub default_pet: Pet,
    pub insert_ad_position: usize,
}

/// Thumbnail dimensions. Loaded only for thumbnail requests, so a bad value
/// breaks thumbnails, not the whole site.
#[derive(Debug)]
pub struct ThumbnailSize {
    pub width: u32,
    pub height: u32,
}

impl Config {
    /// Builds a config from a key lookup. Pure, so it can be unit-tested.
    pub fn from_values(get: impl Fn(&str) -> Option<String>) -> Result<Config> {
        let base_url = |k: &str| -> Result<String> {
            let v = get(k).with_context(|| format!("missing variable `{k}`"))?;
            let parsed = url::Url::parse(v.trim())
                .with_context(|| format!("variable `{k}` must be an absolute URL, got `{v}`"))?;
            anyhow::ensure!(
                matches!(parsed.scheme(), "http" | "https"),
                "variable `{k}` must be an http(s) URL, got `{v}`"
            );
            Ok(v.trim().to_owned())
        };
        Ok(Config {
            origin_url: base_url("origin_url")?,
            ad_service_url: base_url("ad_service_url")?,
            resizer_url: base_url("resizer_url")?,
            default_pet: get("default_pet")
                .map_or_else(Pet::default, |v| Pet::from_name_or_default(&v)),
            insert_ad_position: get("insert_ad_position")
                .and_then(|v| v.parse::<usize>().ok())
                .unwrap_or(DEFAULT_AD_INSERTION_POS),
        })
    }

    /// Loads the config from Spin variables.
    pub async fn load() -> Result<Config> {
        let values = load_vars(&CONFIG_KEYS).await;
        Config::from_values(|k| values.get(k).cloned())
    }
}

impl ThumbnailSize {
    /// Parses both dimensions; each must be in `1..=MAX_THUMBNAIL_DIMENSION`.
    pub fn from_values(get: impl Fn(&str) -> Option<String>) -> Result<ThumbnailSize> {
        let dim = |k: &str| -> Result<u32> {
            let raw = get(k).with_context(|| format!("missing variable `{k}`"))?;
            match raw.trim().parse::<u32>() {
                Ok(v) if (1..=MAX_THUMBNAIL_DIMENSION).contains(&v) => Ok(v),
                _ => anyhow::bail!(
                    "variable `{k}` must be a whole number from 1 to {MAX_THUMBNAIL_DIMENSION}, got `{raw}`"
                ),
            }
        };
        Ok(ThumbnailSize {
            width: dim("thumbnail_width")?,
            height: dim("thumbnail_height")?,
        })
    }

    /// Loads the thumbnail size from Spin variables.
    pub async fn load() -> Result<ThumbnailSize> {
        let values = load_vars(&THUMBNAIL_KEYS).await;
        ThumbnailSize::from_values(|k| values.get(k).cloned())
    }
}

async fn load_vars(keys: &[&'static str]) -> std::collections::HashMap<&'static str, String> {
    let mut values = std::collections::HashMap::new();
    for &key in keys {
        if let Ok(v) = spin_sdk::variables::get(key).await {
            values.insert(key, v);
        }
    }
    values
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_defaults_parse() {
        let c = Config::from_values(|k| {
            Some(if k == "default_pet" {
                "".into()
            } else {
                "http://x".into()
            })
        })
        .unwrap();
        assert_eq!(c.origin_url, "http://x");
        assert_eq!(c.default_pet, Pet::Cat);
    }

    #[test]
    fn config_default_pet_falls_back_to_cat() {
        let pet = |v: &'static str| {
            Config::from_values(move |k| {
                Some(if k == "default_pet" {
                    v.into()
                } else {
                    "http://x".into()
                })
            })
            .unwrap()
            .default_pet
        };
        assert_eq!(pet("dog"), Pet::Dog);
        assert_eq!(pet("hamster"), Pet::Cat);
        assert_eq!(
            Config::from_values(|k| (k != "default_pet").then(|| "http://x".into()))
                .unwrap()
                .default_pet,
            Pet::Cat
        );
    }

    #[test]
    fn config_rejects_bad_url() {
        let err = Config::from_values(|k| {
            Some(if k == "origin_url" {
                "not a url".into()
            } else {
                "http://x".into()
            })
        })
        .unwrap_err();
        assert!(format!("{err:#}").contains("origin_url"));
    }

    #[test]
    fn config_loads_without_thumbnail_dims() {
        let c = Config::from_values(|k| match k {
            "thumbnail_width" | "thumbnail_height" => Some("wide".into()),
            "default_pet" => Some("".into()),
            _ => Some("http://x".into()),
        });
        assert!(c.is_ok());
    }

    #[test]
    fn thumbnail_size_bounds() {
        let size = |w: &str, h: &str| {
            let (w, h) = (w.to_owned(), h.to_owned());
            ThumbnailSize::from_values(move |k| {
                Some(if k == "thumbnail_width" {
                    w.clone()
                } else {
                    h.clone()
                })
            })
        };
        assert_eq!(
            size("480", "380").map(|s| (s.width, s.height)).unwrap(),
            (480, 380)
        );
        assert_eq!(
            size("4000", "1").map(|s| (s.width, s.height)).unwrap(),
            (4000, 1)
        );
        assert!(size("0", "380").is_err());
        assert!(size("480", "4001").is_err());
        assert!(format!("{:#}", size("wide", "380").unwrap_err()).contains("thumbnail_width"));
    }
}
