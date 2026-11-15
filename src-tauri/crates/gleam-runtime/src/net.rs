//! Minimal HTTP client for artwork lookups. Requests carry nothing but the
//! URL (an app id or a game name) and a generic user agent: no cookies, no
//! identifiers.

use std::sync::OnceLock;
use std::time::Duration;

const USER_AGENT: &str = "Gleam/0.1";
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const TOTAL_TIMEOUT: Duration = Duration::from_secs(15);
/// Largest JSON response accepted (store search results are a few KB).
const MAX_JSON_BYTES: u64 = 1024 * 1024;

#[derive(Debug)]
pub(crate) enum FetchError {
    /// The server answered 404 / 410: the resource does not exist.
    NotFound,
    /// Anything else (network, timeout, other status, too large).
    Failed(#[allow(dead_code)] String),
}

fn agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        ureq::Agent::config_builder()
            .timeout_connect(Some(CONNECT_TIMEOUT))
            .timeout_global(Some(TOTAL_TIMEOUT))
            .user_agent(USER_AGENT)
            .max_redirects(5)
            .build()
            .into()
    })
}

/// GETs `url` and returns at most `limit` bytes of body.
pub(crate) fn get_bytes(url: &str, limit: u64) -> Result<Vec<u8>, FetchError> {
    let response = agent().get(url).call().map_err(|e| match e {
        ureq::Error::StatusCode(404) | ureq::Error::StatusCode(410) => FetchError::NotFound,
        other => FetchError::Failed(other.to_string()),
    })?;
    response
        .into_body()
        .with_config()
        .limit(limit)
        .read_to_vec()
        .map_err(|e| FetchError::Failed(e.to_string()))
}

pub(crate) fn get_json(url: &str) -> Result<serde_json::Value, FetchError> {
    let bytes = get_bytes(url, MAX_JSON_BYTES)?;
    serde_json::from_slice(&bytes).map_err(|e| FetchError::Failed(e.to_string()))
}

/// Percent-encodes a query-string value (RFC 3986 unreserved characters pass).
pub(crate) fn encode_query(value: &str) -> String {
    let mut out = String::with_capacity(value.len() * 3);
    for b in value.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_encoding() {
        assert_eq!(encode_query("Hades II"), "Hades%20II");
        assert_eq!(encode_query("a&b=c/d?"), "a%26b%3Dc%2Fd%3F");
        assert_eq!(encode_query("Pokémon™"), "Pok%C3%A9mon%E2%84%A2");
    }
}
