//! A narrow adapter for the trusted host's version 1 team service.
//! Request fields never select an origin, path, credential or identity.
use crate::{Answer, Args, required};
use reqwest::{Client, StatusCode, header};
use serde::Deserialize;
use serde_json::{Value, json};
use std::time::Duration;

const PORT: u16 = 39147;
const MAX_REPLY: usize = 1_048_576;
const INVALID: &str = "Invalid team response";
const OFFLINE: &str = "Team offline or timed out. Refresh shared state before retrying.";

fn v4(value: &str) -> bool {
    uuid::Uuid::parse_str(value)
        .is_ok_and(|id| id.get_version_num() == 4 && id.to_string() == value)
}

fn body(operation: &str, args: &Args) -> Answer<Vec<u8>> {
    let fields: &[&str] = match operation {
        "health" | "tasks" | "reviews" | "post_list" => &[],
        "claim" | "lease" => &["task"],
        "complete" | "relinquish" => &["task", "lease"],
        "decide" | "post_decide" => &["id", "fingerprint", "decision"],
        "post_create" => &["title", "copy", "destination", "evidence"],
        "post_confirm" => &["id", "revision", "live"],
        "post_edit" => &["id", "revision", "copy", "destination"],
        "post_receipt" => &["id", "fingerprint", "receipt"],
        _ => return Err("Unsupported team operation".into()),
    };
    for field in fields {
        required(args, field)?;
    }
    let mut payload = Args::new();
    for (name, value) in args {
        if name == "operation" {
            continue;
        }
        let metric = operation == "post_receipt"
            && matches!(
                name.as_str(),
                "qualified" | "prepared_minutes" | "review_minutes" | "corrections"
            );
        if (!metric && !fields.contains(&name.as_str()))
            || value.len() > 8192
            || value.contains('\0')
        {
            return Err("Invalid team fields".into());
        }
        payload.insert(name.clone(), value.clone());
    }
    if let Some(lease) = payload.get("lease")
        && !v4(lease)
    {
        return Err("Invalid device lease".into());
    }
    let bytes = serde_json::to_vec(&payload).map_err(|_| "Invalid team input")?;
    if bytes.len() > 8192 {
        return Err("Team request exceeds 8 KiB".into());
    }
    Ok(bytes)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    version: u32,
    result: Value,
}

fn decode(operation: &str, bytes: &[u8], secret: &str) -> Answer {
    if operation == "health" {
        let health: Value = serde_json::from_slice(bytes).map_err(|_| INVALID)?;
        let capabilities = health["capabilities"].as_array().ok_or(INVALID)?;
        if health["version"] != 1
            || health["transport"] != "loopback"
            || capabilities.len() > 64
            || !capabilities.iter().all(|v| {
                v.as_str().is_some_and(|s| {
                    s.len() <= 40 && s.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')
                })
            })
        {
            return Err(INVALID.into());
        }
        return Ok(json!({"version":1,"transport":"loopback","capabilities":capabilities}));
    }
    let Envelope { version, result } = serde_json::from_slice(bytes).map_err(|_| INVALID)?;
    // Scan the *decoded* value as an echoed credential can be JSON-escaped.
    if version != 1 || result.to_string().contains(secret) {
        return Err(INVALID.into());
    }
    let valid = match operation {
        "tasks" => serde_json::from_value::<Vec<contracts::Task>>(result.clone()).is_ok(),
        "reviews" | "post_list" => result.as_array().is_some_and(|items| {
            items.iter().all(|r| {
                let keys: &[&str] = if operation == "reviews" {
                    &[
                        "id",
                        "agent",
                        "task",
                        "text",
                        "destination",
                        "fingerprint",
                        "runtime",
                    ]
                } else {
                    &[
                        "id",
                        "title",
                        "copy",
                        "destination",
                        "evidence",
                        "live",
                        "status",
                        "fingerprint",
                    ]
                };
                r["expires"].is_i64() && keys.iter().all(|k| r[*k].is_string())
            })
        }),
        "lease" => {
            result["lease"].as_str().is_some_and(v4)
                && result["expires_in"]
                    .as_u64()
                    .is_some_and(|n| (1..=90).contains(&n))
        }
        "relinquish" => result["revoked"] == true,
        "claim" | "complete" | "decide" => result["ok"] == true,
        "post_create" => result["id"].is_string(),
        "post_edit" | "post_confirm" | "post_decide" | "post_receipt" => {
            result["id"].is_string()
                && result["fingerprint"].is_string()
                && result["status"].is_string()
                && result["revision"].is_u64()
        }
        _ => false,
    };
    if !valid {
        return Err(INVALID.into());
    }
    Ok(result)
}

fn transport(cert: &[u8]) -> Answer<Client> {
    const INVALID_CERT: &str = "Invalid pinned team certificate";
    if cert.len() > 16384 {
        return Err(INVALID_CERT.into());
    }
    let pem = std::str::from_utf8(cert).map_err(|_| INVALID_CERT)?.trim();
    if !pem.starts_with("-----BEGIN CERTIFICATE-----")
        || !pem.ends_with("-----END CERTIFICATE-----")
        || pem.matches("-----BEGIN").count() != 1
        || pem.matches("-----END").count() != 1
    {
        return Err(INVALID_CERT.into());
    }
    let pin = reqwest::Certificate::from_pem(cert).map_err(|_| INVALID_CERT)?;
    Client::builder()
        .use_rustls_tls()
        .https_only(true)
        .tls_built_in_root_certs(false)
        .add_root_certificate(pin)
        .http1_only()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .retry(reqwest::retry::never())
        .no_gzip()
        .no_brotli()
        .no_zstd()
        .no_deflate()
        .connect_timeout(Duration::from_secs(2))
        .timeout(Duration::from_secs(12))
        .build()
        .map_err(|_| INVALID_CERT.into())
}

pub async fn call(device: &str, secret: &str, args: &Args, cert: &[u8]) -> Answer {
    let operation = required(args, "operation")?;
    let payload = body(operation, args)?;
    if operation != "health" && (!v4(device) || !v4(secret)) {
        return Err("Invalid team enrollment".into());
    }
    let client = transport(cert)?;
    let url = format!("https://127.0.0.1:{PORT}/v1/{operation}");
    let request = if operation == "health" {
        client.get(url)
    } else {
        client
            .post(url)
            .bearer_auth(&*zeroize::Zeroizing::new(format!("{device}.{secret}")))
            .header(header::CONTENT_TYPE, "application/json")
            .body(payload)
    };
    let mut response = request.send().await.map_err(|_| OFFLINE)?;
    match response.status() {
        StatusCode::OK => (),
        StatusCode::UNAUTHORIZED => return Err("Team credential rejected".into()),
        StatusCode::FORBIDDEN => return Err("Team permission denied".into()),
        StatusCode::CONFLICT => return Err("Team conflict. Refresh shared state.".into()),
        StatusCode::TOO_MANY_REQUESTS => return Err("Team busy. Try again later.".into()),
        _ => return Err("Team request failed. Refresh shared state before retrying.".into()),
    }
    if response.headers().contains_key(header::CONTENT_ENCODING)
        || response
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .is_none_or(|v| v.split(';').next() != Some("application/json"))
        || response
            .content_length()
            .is_some_and(|n| n > MAX_REPLY as u64)
    {
        return Err(INVALID.into());
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| OFFLINE)? {
        if bytes.len() + chunk.len() > MAX_REPLY {
            return Err("Team response exceeds 1 MiB".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    decode(operation, &bytes, secret)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn allowlisted_operation_and_field_validation() {
        let mut args = Args::from([
            ("operation".into(), "claim".into()),
            ("task".into(), "T1".into()),
        ]);
        assert_eq!(body("claim", &args).unwrap(), br#"{"task":"T1"}"#);
        for op in [
            "../tasks",
            "tasks?debug=1",
            "https://example.invalid",
            "start",
            "grant",
        ] {
            assert!(body(op, &args).is_err());
        }
        for key in ["actor", "workspace", "device", "secret", "url", "proxy"] {
            args.insert(key.into(), "value".into());
            assert!(body("claim", &args).is_err());
            args.remove(key);
        }
        assert!(body("complete", &args).is_err());
        args.insert("lease".into(), "bad".into());
        assert!(body("complete", &args).is_err());
        args.remove("lease");
        args.insert("task".into(), "\n".repeat(5000));
        assert!(body("claim", &args).is_err());
    }

    #[tokio::test]
    async fn malformed_enrollment_or_trust_material_fails_closed() {
        let device = uuid::Uuid::new_v4().to_string();
        let secret = uuid::Uuid::new_v4().to_string();
        let args = Args::from([("operation".into(), "tasks".into())]);
        let missing = call(&device, "", &args, b"").await.unwrap_err();
        assert_eq!(missing, "Invalid team enrollment");
        for cert in [
            &b""[..],
            b"bad pin",
            b"-----BEGIN CERTIFICATE-----\nYWJj\n-----END CERTIFICATE-----",
            b"-----BEGIN PRIVATE KEY-----\ninvalid\n-----END PRIVATE KEY-----",
        ] {
            let err = call(&device, &secret, &args, cert).await.unwrap_err();
            assert_eq!(err, "Invalid pinned team certificate");
            assert!(!err.contains(&secret));
        }
    }

    #[test]
    fn response_shape_version_and_credential_redaction() {
        assert_eq!(
            decode("tasks", br#"{"version":1,"result":[]}"#, "private").unwrap(),
            json!([])
        );
        assert!(decode("tasks", br#"{"version":2,"result":[]}"#, "private").is_err());
        assert!(decode("reviews", br#"{"version":1,"result":[{}]}"#, "private").is_err());
        assert!(
            decode(
                "lease",
                br#"{"version":1,"result":{"lease":"bad","expires_in":2}}"#,
                "private"
            )
            .is_err()
        );
        let echoed = br#"{"version":1,"result":{"ok":true,"other":"pr\u0069vate"}}"#;
        assert_eq!(decode("decide", echoed, "private").unwrap_err(), INVALID);
        assert!(
            decode(
                "health",
                br#"{"version":1,"transport":"remote","capabilities":[]}"#,
                ""
            )
            .is_err()
        );
    }
}
