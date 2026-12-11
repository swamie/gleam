//! Artwork from the publishers' own public sources, for launchers whose
//! games Steam's CDN does not cover:
//!
//! - **Riot Games**: the Riot Client's public configuration names a "theme
//!   manifest" per product, which lists the product's official images.
//! - **Xbox / Microsoft Store**: the Store's public catalogue lists a
//!   product's images by Store id.
//!
//! Both are plain, unauthenticated HTTPS reads that carry nothing but the
//! product's public id. The parsing is pure and unit-tested; the two
//! `lookup_*` functions only add the requests.

use crate::net;
use serde_json::Value;

/// Links to a game's official artwork.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ArtLinks {
    pub cover: Option<String>,
    pub hero: Option<String>,
}

/// Riot product ids are lower-case words such as `valorant` or `league_of_legends`.
fn valid_riot_product(product: &str) -> bool {
    !product.is_empty() && product.len() <= 40 && product.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// Microsoft Store product ids are 12 alphanumeric characters (allow a little slack).
fn valid_store_id(id: &str) -> bool {
    (8..=16).contains(&id.len()) && id.chars().all(|c| c.is_ascii_alphanumeric())
}

pub(crate) fn lookup_riot(product: &str) -> ArtLinks {
    if !valid_riot_product(product) {
        return ArtLinks::default();
    }
    let config_url =
        format!("https://clientconfig.rpg.riotgames.com/api/v1/config/public?namespace=keystone.products.{product}.patchlines");
    let Ok(config) = net::get_json(&config_url) else { return ArtLinks::default() };
    // Some of the manifests a product lists do not exist (League of Legends
    // names per-region files that answer 404), so try a few, best first.
    for manifest_url in theme_manifests(&config).into_iter().take(MAX_MANIFEST_TRIES) {
        let Ok(manifest) = net::get_json(&manifest_url) else { continue };
        let links = parse_riot_theme(&manifest, &manifest_url);
        if links != ArtLinks::default() {
            return links;
        }
    }
    ArtLinks::default()
}

/// How many of a product's theme manifests are tried before giving up.
const MAX_MANIFEST_TRIES: usize = 5;

pub(crate) fn lookup_store(store_id: &str) -> ArtLinks {
    if !valid_store_id(store_id) {
        return ArtLinks::default();
    }
    let url = format!("https://displaycatalog.mp.microsoft.com/v7.0/products?bigIds={store_id}&market=US&languages=en-us");
    match net::get_json(&url) {
        Ok(json) => parse_store_images(&json),
        Err(_) => ArtLinks::default(),
    }
}

/// Only Riot's own hosts are followed, and only over HTTPS.
fn riot_host_ok(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("").to_ascii_lowercase();
    host.ends_with(".riotcdn.net") || host.ends_with(".riotgames.com")
}

/// The product's theme manifest URLs from the client configuration, most
/// promising first: the plain `manifest.json` / `manifest_default.json`
/// before per-region variants, and shorter (less specific) paths first.
pub(crate) fn theme_manifests(config: &Value) -> Vec<String> {
    fn collect(value: &Value, out: &mut Vec<String>) {
        match value {
            Value::Object(map) => {
                for (key, v) in map {
                    if matches!(key.as_str(), "theme_manifest" | "default_theme_manifest") {
                        if let Some(s) = v.as_str() {
                            out.push(s.to_string());
                        }
                    }
                    collect(v, out);
                }
            }
            Value::Array(list) => list.iter().for_each(|v| collect(v, out)),
            _ => {}
        }
    }
    let mut found = Vec::new();
    collect(config, &mut found);
    found.retain(|u| riot_host_ok(u));
    found.sort();
    found.dedup();
    let generic = |u: &String| u.ends_with("/manifest.json") || u.ends_with("/manifest_default.json");
    found.sort_by_key(|u| (!generic(u), u.len()));
    found
}

/// Picks the card image (cover) and key art (splash) out of a theme manifest.
/// Paths in the manifest are relative to the manifest's own URL.
pub(crate) fn parse_riot_theme(manifest: &Value, manifest_url: &str) -> ArtLinks {
    let text = |path: &[&str]| -> Option<String> {
        let mut v = manifest;
        for key in path {
            v = v.get(key)?;
        }
        v.as_str().filter(|s| !s.trim().is_empty()).and_then(|rel| resolve_relative(manifest_url, rel)).filter(|u| riot_host_ok(u))
    };
    ArtLinks {
        cover: text(&["game_library", "game_card_image"]).or_else(|| text(&["game_library", "product_card_image"])),
        hero: text(&["product_image"])
            .or_else(|| text(&["product_details", "background_image"]))
            .or_else(|| text(&["splash_image"])),
    }
}

/// Resolves `rel` (`../a/b.png`, `./b.png`, `b.png`, `/a/b.png` or a full
/// URL) against the URL of the document it appeared in.
pub(crate) fn resolve_relative(base_url: &str, rel: &str) -> Option<String> {
    let rel = rel.trim();
    if rel.starts_with("https://") {
        return Some(rel.to_string());
    }
    if rel.contains("://") || rel.starts_with("//") {
        return None;
    }
    let rest = base_url.strip_prefix("https://")?;
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let path = path.split(['?', '#']).next().unwrap_or("");
    // Directory of the base document.
    let mut segments: Vec<&str> = if rel.starts_with('/') {
        Vec::new()
    } else {
        let mut dir: Vec<&str> = path.split('/').collect();
        dir.pop();
        dir
    };
    for part in rel.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                segments.pop();
            }
            p => segments.push(p),
        }
    }
    if segments.is_empty() {
        return None;
    }
    Some(format!("https://{host}/{}", segments.join("/")))
}

/// Picks a portrait cover and a wide splash from a Store catalogue answer.
pub(crate) fn parse_store_images(json: &Value) -> ArtLinks {
    let images: Vec<(&str, String)> = json
        .get("Products")
        .and_then(|p| p.get(0))
        .and_then(|p| p.get("LocalizedProperties"))
        .and_then(|l| l.get(0))
        .and_then(|l| l.get("Images"))
        .and_then(|i| i.as_array())
        .into_iter()
        .flatten()
        .filter_map(|image| {
            let purpose = image.get("ImagePurpose")?.as_str()?;
            let uri = image.get("Uri")?.as_str()?;
            let url = if let Some(rest) = uri.strip_prefix("//") {
                format!("https://{rest}")
            } else if uri.starts_with("https://") {
                uri.to_string()
            } else {
                return None;
            };
            Some((purpose, url))
        })
        .collect();
    let first = |purposes: &[&str]| {
        purposes.iter().find_map(|wanted| images.iter().find(|(p, _)| p.eq_ignore_ascii_case(wanted)).map(|(_, u)| u.clone()))
    };
    ArtLinks { cover: first(&["Poster", "BrandedKeyArt", "BoxArt"]), hero: first(&["SuperHeroArt", "TitledHeroArt"]) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const MANIFEST: &str = "https://valorant.secure.dyn.riotcdn.net/channels/public/rccontent/theme/03/manifest.json";

    #[test]
    fn relative_paths_resolve_against_the_manifest() {
        let at = |rel| resolve_relative(MANIFEST, rel);
        assert_eq!(at("../game-card-image.png").as_deref(), Some("https://valorant.secure.dyn.riotcdn.net/channels/public/rccontent/theme/game-card-image.png"));
        assert_eq!(at("./a.png").as_deref(), Some("https://valorant.secure.dyn.riotcdn.net/channels/public/rccontent/theme/03/a.png"));
        assert_eq!(at("b/c.jpg").as_deref(), Some("https://valorant.secure.dyn.riotcdn.net/channels/public/rccontent/theme/03/b/c.jpg"));
        assert_eq!(at("/x/y.png").as_deref(), Some("https://valorant.secure.dyn.riotcdn.net/x/y.png"));
        assert_eq!(at("https://other.riotcdn.net/z.png").as_deref(), Some("https://other.riotcdn.net/z.png"));
        // Climbing above the root just stops at the root.
        assert_eq!(at("../../../../../../../../q.png").as_deref(), Some("https://valorant.secure.dyn.riotcdn.net/q.png"));
        // Other schemes and protocol-relative links are refused.
        assert_eq!(at("http://insecure.example/a.png"), None);
        assert_eq!(at("//evil.example/a.png"), None);
        assert_eq!(at("file:///c:/x.png"), None);
    }

    #[test]
    fn the_plain_theme_manifest_is_preferred_and_foreign_hosts_ignored() {
        let config = json!({
            "keystone.products.valorant.patchlines.live": {
                "locale_data": { "default_theme_manifest": "https://valorant.secure.dyn.riotcdn.net/x/theme/03/manifest_de.json" },
                "metadata": { "default": { "theme_manifest": "https://valorant.secure.dyn.riotcdn.net/x/theme/03/manifest.json" } },
                "elsewhere": [{ "theme_manifest": "https://evil.example/manifest.json" }, { "theme_manifest": "http://valorant.secure.dyn.riotcdn.net/plain/manifest.json" }]
            }
        });
        assert_eq!(
            theme_manifests(&config),
            vec![
                "https://valorant.secure.dyn.riotcdn.net/x/theme/03/manifest.json".to_string(),
                "https://valorant.secure.dyn.riotcdn.net/x/theme/03/manifest_de.json".to_string(),
            ]
        );
        assert!(theme_manifests(&json!({ "a": { "theme_manifest": "https://evil.example/manifest.json" } })).is_empty());
        assert!(theme_manifests(&json!({})).is_empty());

        // League of Legends lists per-region files (which may not exist) next
        // to a default one: the default is tried first, then the shortest.
        let lol = json!({ "p": [
            { "theme_manifest": "https://lol.secure.dyn.riotcdn.net/c/theme/16.24/EUW/manifest_euw.json" },
            { "theme_manifest": "https://lol.secure.dyn.riotcdn.net/c/theme/manifest_twn.json" },
            { "default_theme_manifest": "https://lol.secure.dyn.riotcdn.net/c/theme/manifest_default.json" },
            { "theme_manifest": "https://lol.secure.dyn.riotcdn.net/c/theme/manifest_twn.json" }
        ] });
        assert_eq!(
            theme_manifests(&lol),
            vec![
                "https://lol.secure.dyn.riotcdn.net/c/theme/manifest_default.json".to_string(),
                "https://lol.secure.dyn.riotcdn.net/c/theme/manifest_twn.json".to_string(),
                "https://lol.secure.dyn.riotcdn.net/c/theme/16.24/EUW/manifest_euw.json".to_string(),
            ]
        );
    }

    #[test]
    fn riot_theme_gives_card_and_key_art() {
        let manifest = json!({
            "product_image": "../product-image.png",
            "splash_image": "../product-image-centered.png",
            "game_library": { "game_card_image": "../game-card-image.png", "product_card_image": "../product-card-image.png" },
            "product_details": { "background_image": "../product-details-background-image.jpg" }
        });
        let links = parse_riot_theme(&manifest, MANIFEST);
        assert_eq!(links.cover.as_deref(), Some("https://valorant.secure.dyn.riotcdn.net/channels/public/rccontent/theme/game-card-image.png"));
        assert_eq!(links.hero.as_deref(), Some("https://valorant.secure.dyn.riotcdn.net/channels/public/rccontent/theme/product-image.png"));

        // Fallbacks, and an image that points off Riot's hosts is dropped.
        let sparse = json!({ "product_details": { "background_image": "bg.jpg" }, "game_library": { "game_card_image": "https://evil.example/c.png" } });
        let links = parse_riot_theme(&sparse, MANIFEST);
        assert_eq!(links.cover, None);
        assert_eq!(links.hero.as_deref(), Some("https://valorant.secure.dyn.riotcdn.net/channels/public/rccontent/theme/03/bg.jpg"));
        assert_eq!(parse_riot_theme(&json!({}), MANIFEST), ArtLinks::default());
    }

    #[test]
    fn store_catalogue_gives_poster_and_hero_art() {
        let answer = json!({ "Products": [{ "LocalizedProperties": [{ "Images": [
            { "ImagePurpose": "Logo", "Uri": "//store-images.s-microsoft.com/image/apps.1.logo" },
            { "ImagePurpose": "BoxArt", "Uri": "//store-images.s-microsoft.com/image/apps.2.box" },
            { "ImagePurpose": "TitledHeroArt", "Uri": "//store-images.s-microsoft.com/image/apps.3.titled" },
            { "ImagePurpose": "SuperHeroArt", "Uri": "//store-images.s-microsoft.com/image/apps.4.super" },
            { "ImagePurpose": "Poster", "Uri": "//store-images.s-microsoft.com/image/apps.5.poster" },
            { "ImagePurpose": "Screenshot", "Uri": "http://insecure.example/shot" }
        ] }] }] });
        let links = parse_store_images(&answer);
        assert_eq!(links.cover.as_deref(), Some("https://store-images.s-microsoft.com/image/apps.5.poster"));
        assert_eq!(links.hero.as_deref(), Some("https://store-images.s-microsoft.com/image/apps.4.super"));

        // No poster: square box art is better than nothing; no hero art: none.
        let small = json!({ "Products": [{ "LocalizedProperties": [{ "Images": [
            { "ImagePurpose": "BoxArt", "Uri": "//store-images.s-microsoft.com/image/apps.2.box" }
        ] }] }] });
        let links = parse_store_images(&small);
        assert_eq!(links.cover.as_deref(), Some("https://store-images.s-microsoft.com/image/apps.2.box"));
        assert_eq!(links.hero, None);
        assert_eq!(parse_store_images(&json!({ "Products": [] })), ArtLinks::default());
    }

    #[test]
    fn ids_are_validated_before_they_reach_a_url() {
        assert!(valid_riot_product("valorant") && valid_riot_product("league_of_legends"));
        assert!(!valid_riot_product("") && !valid_riot_product("Valorant") && !valid_riot_product("a&b=c") && !valid_riot_product("../x"));
        assert!(valid_store_id("9NBLGGH2JHXJ"));
        assert!(!valid_store_id("short") && !valid_store_id("9NBLGGH2JHXJ&x=1") && !valid_store_id(""));
        // Invalid ids never produce a request, just no links.
        assert_eq!(lookup_riot("../etc"), ArtLinks::default());
        assert_eq!(lookup_store("not a store id"), ArtLinks::default());
    }

    #[test]
    #[ignore = "network"]
    fn live_lookups_find_official_art() {
        let riot = lookup_riot("valorant");
        assert!(riot.cover.is_some() && riot.hero.is_some(), "{riot:?}");
        let lol = lookup_riot("league_of_legends");
        assert!(lol.cover.is_some() && lol.hero.is_some(), "{lol:?}");
        let store = lookup_store("9NBLGGH2JHXJ");
        assert!(store.cover.is_some() && store.hero.is_some(), "{store:?}");
    }
}
