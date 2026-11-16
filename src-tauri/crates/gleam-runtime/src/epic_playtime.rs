//! One-time import of the playtime Epic Games has recorded for an account.
//!
//! Epic keeps playtime on its servers only; nothing on disk has it. The user
//! signs in on Epic's own website in their own browser, Epic shows a
//! single-use code, and the user pastes that code into Gleam. Gleam trades
//! it for a short-lived session, reads the playtime list, and ends the
//! session again. Gleam never sees the password, and it stores nothing: no
//! code, no token, no account id.
//!
//! This is the route open-source launchers (Legendary, Heroic, Playnite) use.
//! The service is Epic's own launcher API and is not publicly documented, so
//! it can change or stop working without notice; every failure here is an
//! ordinary error, never a panic.

use crate::net::encode_query;
use crate::RuntimeError;
use std::sync::OnceLock;
use std::time::Duration;

/// The Epic Games Launcher's own public client id. Every third-party
/// launcher signs in as this client; it identifies the app, not the user.
const CLIENT_ID: &str = "34a02cf8f4414e29b15921876da36f9a";
/// `base64(client id ":" client secret)` for that same public launcher client.
const CLIENT_BASIC_AUTH: &str =
    "MzRhMDJjZjhmNDQxNGUyOWIxNTkyMTg3NmRhMzZmOWE6ZGFhZmJjY2M3Mzc3NDUwMzlkZmZlNTNkOTRmYzc2Y2Y=";

const ACCOUNT_HOST: &str = "account-public-service-prod03.ol.epicgames.com";
const LIBRARY_HOST: &str = "library-service.live.use1a.on.epicgames.com";

const CONNECT_TIMEOUT: Duration = Duration::from_secs(8);
const TOTAL_TIMEOUT: Duration = Duration::from_secs(25);
const MAX_BODY: u64 = 4 * 1024 * 1024;

/// Playtime Epic has on record for one game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EpicPlaytime {
    /// Epic's `AppName` for the game (what Gleam stores as the source id).
    pub app_name: String,
    pub secs: u64,
}

/// The page on epicgames.com where the user signs in. After signing in, Epic
/// shows a short block of text containing `"authorizationCode"`.
pub fn sign_in_url() -> String {
    let redirect = format!("https://www.epicgames.com/id/api/redirect?clientId={CLIENT_ID}&responseType=code");
    format!("https://www.epicgames.com/id/login?redirectUrl={}", encode_query(&redirect))
}

/// Reads the playtime list for the account that produced `pasted`, which is
/// either the bare code or the whole text Epic showed after the sign-in.
pub fn fetch(pasted: &str) -> Result<Vec<EpicPlaytime>, RuntimeError> {
    let code = extract_code(pasted).ok_or_else(|| {
        RuntimeError::Other(
            "That doesn't contain a sign-in code. After signing in, Epic shows a line like \"authorizationCode\": \"…\"; copy that page's text and paste it here. If it says null, sign in on that page first."
                .into(),
        )
    })?;

    let (status, body) = post_form(
        &format!("https://{ACCOUNT_HOST}/account/api/oauth/token"),
        &format!("basic {CLIENT_BASIC_AUTH}"),
        &[("grant_type", "authorization_code"), ("code", &code), ("token_type", "eg1")],
    )?;
    let session = parse_session(status, &body)?;

    let result = get(
        &format!("https://{LIBRARY_HOST}/library/api/public/playtime/account/{}/all", encode_query(&session.account_id)),
        &format!("bearer {}", session.access_token),
    )
    .and_then(|(status, body)| {
        if status != 200 {
            return Err(RuntimeError::Other(format!(
                "Epic's playtime service answered with an error ({status}). It is not a public service and may have changed."
            )));
        }
        parse_playtime(&body)
    });

    // Whatever happened, don't leave the session open.
    end_session(&session.access_token);
    result
}

struct Session {
    access_token: String,
    account_id: String,
}

/// Finds the sign-in code in what the user pasted: the bare code, Epic's
/// JSON (`"authorizationCode":"…"`), or a URL with `code=…`.
pub(crate) fn extract_code(pasted: &str) -> Option<String> {
    let text = pasted.trim();
    let is_code = |s: &str| (16..=128).contains(&s.len()) && s.chars().all(|c| c.is_ascii_alphanumeric());

    if is_code(text) {
        return Some(text.to_string());
    }
    if let Some(at) = text.find("authorizationCode") {
        // The value is the next quoted string after the key (null has none).
        let rest = &text[at + "authorizationCode".len()..];
        let rest = rest.trim_start_matches(|c: char| c == '"' || c == ':' || c.is_whitespace());
        let value: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
        // `null` is what Epic shows when nobody is signed in.
        return (is_code(&value) && rest.len() > value.len()).then_some(value);
    }
    if let Some(at) = text.find("code=") {
        let value: String = text[at + 5..].chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
        return is_code(&value).then_some(value);
    }
    None
}

fn parse_session(status: u16, body: &[u8]) -> Result<Session, RuntimeError> {
    let json: serde_json::Value = serde_json::from_slice(body).unwrap_or(serde_json::Value::Null);
    if status != 200 {
        let code = json.get("errorCode").and_then(|v| v.as_str()).unwrap_or("");
        let message = if code.contains("authorization_code") || code.contains("invalid_grant") {
            "Epic didn't accept that code. A code works once and expires after a few minutes: open the sign-in page again, copy the new code and paste it straight away.".to_string()
        } else if code.contains("client") {
            "Epic no longer accepts the sign-in method this import relies on. Gleam needs an update before Epic playtime can be imported again.".to_string()
        } else {
            let detail = json.get("errorMessage").and_then(|v| v.as_str()).unwrap_or("no details given");
            format!("Epic refused the sign-in ({status}): {detail}")
        };
        return Err(RuntimeError::Other(message));
    }
    let field = |name: &str| json.get(name).and_then(|v| v.as_str()).filter(|s| !s.is_empty()).map(str::to_string);
    match (field("access_token"), field("account_id")) {
        (Some(access_token), Some(account_id)) => Ok(Session { access_token, account_id }),
        _ => Err(RuntimeError::Other("Epic's sign-in answer was not in the expected form".into())),
    }
}

/// Parses `[{"artifactId": "<AppName>", "totalTime": <seconds>}, …]`.
pub(crate) fn parse_playtime(body: &[u8]) -> Result<Vec<EpicPlaytime>, RuntimeError> {
    let json: serde_json::Value = serde_json::from_slice(body)
        .map_err(|_| RuntimeError::Other("Epic's playtime answer was not in the expected form".into()))?;
    let items = json
        .as_array()
        .ok_or_else(|| RuntimeError::Other("Epic's playtime answer was not in the expected form".into()))?;
    let mut out: Vec<EpicPlaytime> = Vec::new();
    for item in items {
        let Some(app_name) = item.get("artifactId").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) else {
            continue;
        };
        let secs = item
            .get("totalTime")
            .and_then(|v| v.as_u64().or_else(|| v.as_f64().filter(|f| *f >= 0.0).map(|f| f as u64)))
            .unwrap_or(0);
        match out.iter_mut().find(|p| p.app_name == app_name) {
            Some(existing) => existing.secs = existing.secs.max(secs),
            None => out.push(EpicPlaytime { app_name: app_name.to_string(), secs }),
        }
    }
    Ok(out)
}

fn end_session(access_token: &str) {
    let url = format!("https://{ACCOUNT_HOST}/account/api/oauth/sessions/kill/{}", encode_query(access_token));
    let _ = agent().delete(&url).header("Authorization", &format!("bearer {access_token}")).call();
}

/// Statuses are returned, not turned into errors, so Epic's error body can be read.
fn agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        ureq::Agent::config_builder()
            .timeout_connect(Some(CONNECT_TIMEOUT))
            .timeout_global(Some(TOTAL_TIMEOUT))
            .user_agent("Gleam/0.1")
            .http_status_as_error(false)
            .max_redirects(0)
            .build()
            .into()
    })
}

fn network_error(e: ureq::Error) -> RuntimeError {
    RuntimeError::Other(format!("Could not reach Epic Games: {e}"))
}

fn read(response: ureq::http::Response<ureq::Body>) -> Result<(u16, Vec<u8>), RuntimeError> {
    let status = response.status().as_u16();
    let body = response.into_body().with_config().limit(MAX_BODY).read_to_vec().map_err(network_error)?;
    Ok((status, body))
}

fn post_form(url: &str, authorization: &str, form: &[(&str, &str)]) -> Result<(u16, Vec<u8>), RuntimeError> {
    let response = agent()
        .post(url)
        .header("Authorization", authorization)
        .send_form(form.iter().copied())
        .map_err(network_error)?;
    read(response)
}

fn get(url: &str, authorization: &str) -> Result<(u16, Vec<u8>), RuntimeError> {
    let response = agent().get(url).header("Authorization", authorization).call().map_err(network_error)?;
    read(response)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CODE: &str = "0123456789abcdef0123456789abcdef";

    #[test]
    fn the_sign_in_url_sends_the_user_to_epic_and_back_to_the_code_page() {
        let url = sign_in_url();
        assert!(url.starts_with("https://www.epicgames.com/id/login?redirectUrl=https%3A%2F%2Fwww.epicgames.com%2Fid%2Fapi%2Fredirect"));
        assert!(url.ends_with("responseType%3Dcode"));
        assert!(url.contains(CLIENT_ID));
    }

    #[test]
    fn the_code_is_found_however_it_is_pasted() {
        assert_eq!(extract_code(CODE).as_deref(), Some(CODE));
        assert_eq!(extract_code(&format!("  {CODE}\r\n")).as_deref(), Some(CODE));
        let json = format!(
            "{{\"warning\":\"Do not share this code with any 3rd party service.\",\"redirectUrl\":\"https://localhost/launcher/authorized?code={CODE}\",\"authorizationCode\":\"{CODE}\",\"exchangeCode\":null,\"sid\":null}}"
        );
        assert_eq!(extract_code(&json).as_deref(), Some(CODE));
        // Browsers that pretty-print JSON.
        assert_eq!(extract_code(&format!("authorizationCode:\t\"{CODE}\"")).as_deref(), Some(CODE));
        assert_eq!(extract_code(&format!("https://localhost/launcher/authorized?code={CODE}")).as_deref(), Some(CODE));
    }

    #[test]
    fn text_without_a_code_is_refused() {
        assert_eq!(extract_code(""), None);
        assert_eq!(extract_code("hello there"), None);
        assert_eq!(extract_code("short"), None);
        // Not signed in: Epic answers with null.
        assert_eq!(extract_code("{\"redirectUrl\":null,\"authorizationCode\":null,\"sid\":null}"), None);
        // A password-looking string with symbols is not a code.
        assert_eq!(extract_code("correct horse battery staple!"), None);
    }

    #[test]
    fn playtime_is_parsed_and_tolerates_surprises() {
        let body = br#"[
            {"accountId":"abc","artifactId":"Fortnite","totalTime":30000},
            {"accountId":"abc","artifactId":"Sugar","totalTime":120.9},
            {"accountId":"abc","artifactId":"Fortnite","totalTime":100},
            {"accountId":"abc","artifactId":"","totalTime":5},
            {"accountId":"abc","totalTime":5},
            {"accountId":"abc","artifactId":"NoTime"}
        ]"#;
        let list = parse_playtime(body).unwrap();
        assert_eq!(
            list,
            vec![
                EpicPlaytime { app_name: "Fortnite".into(), secs: 30000 },
                EpicPlaytime { app_name: "Sugar".into(), secs: 120 },
                EpicPlaytime { app_name: "NoTime".into(), secs: 0 },
            ]
        );
        assert_eq!(parse_playtime(b"[]").unwrap(), vec![]);
        assert!(parse_playtime(b"{\"errorCode\":\"x\"}").is_err());
        assert!(parse_playtime(b"<html>").is_err());
    }

    #[test]
    fn sign_in_answers_are_turned_into_sessions_or_plain_errors() {
        let ok = br#"{"access_token":"tok","expires_in":28800,"account_id":"acc123","refresh_token":"r"}"#;
        let session = parse_session(200, ok).unwrap();
        assert_eq!(session.access_token, "tok");
        assert_eq!(session.account_id, "acc123");

        let used = br#"{"errorCode":"errors.com.epicgames.account.oauth.authorization_code_not_found","errorMessage":"Sorry the authorization code you supplied was not found. It is possible that it was no longer valid"}"#;
        let err = parse_session(400, used).err().unwrap().to_string();
        assert!(err.contains("works once"), "{err}");

        // Epic also answers 400 when it rejects the client: that must not be
        // reported as an expired code.
        let client = br#"{"errorCode":"errors.com.epicgames.account.invalid_client_credentials","errorMessage":"Sorry the client credentials you are using are invalid"}"#;
        let err = parse_session(400, client).err().unwrap().to_string();
        assert!(err.contains("needs an update") && !err.contains("works once"), "{err}");

        let other = br#"{"errorCode":"errors.com.epicgames.common.server_error","errorMessage":"Server is busy"}"#;
        let err = parse_session(503, other).err().unwrap().to_string();
        assert!(err.contains("503") && err.contains("Server is busy"), "{err}");

        assert!(parse_session(200, b"{}").is_err());
        assert!(parse_session(200, b"not json").is_err());
    }

    /// Talks to Epic with a made-up code: proves the request is well-formed
    /// (Epic answers "code not found" rather than rejecting the client).
    #[test]
    #[ignore = "network"]
    fn a_made_up_code_is_rejected_by_epic_as_an_unknown_code() {
        let err = fetch(CODE).err().unwrap().to_string();
        assert!(err.contains("works once"), "{err}");
    }
}
