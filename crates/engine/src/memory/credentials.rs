//! Heuristic screening for local display copies and export boundaries.
//! Keep prefix delimiters even in the compiled binary. Adjacent literals
//! can otherwise resemble a single long credential.
use serde_json::Value;

const MARKERS: &str = concat!(
    "-----begin private key-----\n",
    "-----begin encrypted private key-----\n",
    "-----begin rsa private key-----\n",
    "-----begin ec private key-----\n",
    "-----begin dsa private key-----\n",
    "-----begin openssh private key-----\n",
    "-----begin pgp private key block-----\n",
    "authorization: bearer \n",
    "api_key=\n",
    "password=\n",
    "github_pat_\n",
    "sk-proj-\n",
    "sk-ant-\n",
);

// Recognize JSON, environment, query-string and header assignments. Only
// inspect the adjacent name, so prose about password requirements or key
// rotation stays usable. Prefixes like SERVICE_API_KEY are common.
fn assignment(left: &str, right: &str) -> bool {
    let name = left.trim_end().trim_end_matches(['"', '\'']).trim_end();
    let value = right
        .trim_start()
        .trim_start_matches(['"', '\''])
        .trim_start();
    if value.is_empty() || value.starts_with([',', '}', ']']) {
        return false;
    }
    let field = name
        .rsplit(|c: char| !c.is_ascii_alphanumeric() && !matches!(c, '-' | '_'))
        .next()
        .unwrap_or("");
    if matches!(field, "authorization" | "proxy-authorization") {
        return value
            .split_whitespace()
            .next()
            .is_some_and(|s| matches!(s, "bearer" | "basic" | "token" | "digest"));
    }
    [
        "password",
        "passwd",
        "api_key",
        "api-key",
        "apikey",
        "api key",
        "client_secret",
        "client-secret",
        "clientsecret",
        "client secret",
        "access_token",
        "access-token",
        "accesstoken",
        "access token",
        "refresh_token",
        "refresh-token",
        "refreshtoken",
        "refresh token",
        "auth_token",
        "auth-token",
        "authtoken",
        "secret_access_key",
    ]
    .iter()
    .any(|key| {
        name.strip_suffix(key)
            .is_some_and(|prefix| !prefix.ends_with(|c: char| c.is_ascii_alphanumeric()))
    })
}

fn token(word: &str) -> bool {
    let bytes = word.as_bytes();
    // Preserve matches next to punctuation in IDs and filenames.
    if bytes.windows(40).any(|s| {
        matches!(
            &s[..4],
            b"ghp_" | b"gho_" | b"ghu_" | b"ghs_" | b"ghr_" | b"npm_"
        ) && s[4..].iter().all(u8::is_ascii_alphanumeric)
    }) {
        return true;
    }
    if bytes.len() == 20
        && matches!(&bytes[..4], b"akia" | b"asia")
        && bytes[4..20].iter().all(u8::is_ascii_alphanumeric)
    {
        return true;
    }
    (word.starts_with("sk-") && word.len() >= 38)
        || (word.len() >= 30
            && matches!(
                &bytes[..5],
                b"xoxb-" | b"xoxa-" | b"xoxp-" | b"xoxr-" | b"xoxs-"
            ))
}

fn plain(raw: &str) -> bool {
    let lower = raw.to_ascii_lowercase();
    let text = lower.as_str();
    if MARKERS.lines().any(|marker| text.contains(marker)) {
        return true;
    }
    if text
        .match_indices(['=', ':'])
        .any(|(i, _)| assignment(&text[..i], &text[i + 1..]))
    {
        return true;
    }
    // A port or an email address in a path is not a user:password pair.
    if text.split("://").skip(1).any(|rest| {
        let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
        authority
            .split_once('@')
            .and_then(|(user, _)| user.split_once(':'))
            .is_some_and(|(_, password)| {
                !password.is_empty() && !password.contains(char::is_whitespace)
            })
    }) {
        return true;
    }
    let mut bearer = false;
    for word in text.split_whitespace() {
        if bearer
            && word.len() >= 12
            && word
                .bytes()
                .any(|b| b.is_ascii_digit() || matches!(b, b'-' | b'_' | b'.'))
        {
            return true;
        }
        bearer = word == "bearer";
        if word
            .split(|c: char| !c.is_ascii_alphanumeric() && !matches!(c, '_' | '-'))
            .any(token)
        {
            return true;
        }
    }
    false
}

// Decode JSON escapes only for inspection. Leave the stored and signed
// bytes untouched, including when a string embeds another configuration.
fn decoded(value: &Value) -> bool {
    match value {
        Value::Array(values) => values.iter().any(decoded),
        Value::Object(map) => map.iter().any(|(name, value)| {
            value
                .as_str()
                .is_some_and(|s| assignment(&name.to_ascii_lowercase(), &s.to_ascii_lowercase()))
                || plain(name)
                || decoded(value)
        }),
        Value::String(s) => plain(s),
        _ => false,
    }
}

pub(crate) fn contains_credential(value: &str) -> bool {
    plain(value)
        || (value.contains('\\')
            && serde_json::from_str::<Value>(value.trim_start_matches('\u{feff}'))
                .is_ok_and(|v| decoded(&v)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn credential_markers_remain_separate_and_case_insensitive() {
        for marker in MARKERS.lines() {
            assert!(!marker.is_empty());
            assert!(contains_credential(&format!(
                "Note: {}placeholder",
                marker.to_uppercase()
            )));
        }
        for kind in ['p', 'o', 'u', 's', 'r'] {
            assert!(contains_credential(&format!("gh{kind}_{}", "x".repeat(36))));
        }
    }

    #[test]
    fn assignments_urls_and_tokens_are_detected_without_rejecting_ordinary_notes() {
        for secret in [
            "proxy-Authorization :\tBasic fixture",
            "Bearer fixture-token",
            "X-API-Key:\tfoo",
            "DB_PASSWORD = 'sample'",
            "client secret : test",
            r#"{"credentials":[{"AccessToken" : "fixture"}]}"#,
            r#"{"credentials":{"pass\u0077ord":"fixture"}}"#,
            r#"{"embedded":"{\"clientSecret\":\"sample\"}"}"#,
            "postgres://demo:fixture@localhost/database",
            "?refresh_token=demo",
            "client-secret = demo",
            &format!("npm_{}", "z".repeat(36)),
            &format!("archive-ghp_{}", "z".repeat(36)),
            &format!("sk-{}", "z".repeat(35)),
            &format!("xoxb-{}", "1".repeat(25)),
            &format!("AKIA{}", "Z".repeat(16)),
        ] {
            assert!(contains_credential(secret), "{secret:?}");
        }
        for safe in [
            "Check password requirements and the ghp_ prefix.",
            "",
            "Password rotation: quarterly",
            "Authorization: pending",
            "See https://localhost:5000/a@b",
            "apiKeyHint: mandatory",
            &format!("task-{}", "z".repeat(36)),
            "A summary of API keys",
            "test_sk-short",
            "Basic problem solving",
            "-----BEGIN PUBLIC KEY-----",
            "Access token cost per run",
            "Review ĐIỆN and Straße",
        ] {
            assert!(!contains_credential(safe), "{safe:?}");
        }
    }
}
