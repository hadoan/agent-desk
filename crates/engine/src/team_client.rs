//! A narrow adapter for the trusted host's version 1 team service.
//! Request fields never select an origin, path, credential or identity.
use crate::{Answer, Args};
use contracts::{Fault, FaultCode};
use contracts::{
    responses::{TeamHealth, TeamLease, TeamResult},
    team::TeamOperation,
};
use reqwest::{Client, StatusCode, header};
use serde::Deserialize;
use serde_json::Value;
use std::time::Duration;

const PORT: u16 = 39147;
const MAX_REPLY: usize = 1_048_576;
const INVALID: &str = "Invalid team response";
const OFFLINE: &str = "Team offline or timed out. Refresh shared state before retrying.";

fn v4(value: &str) -> bool {
    uuid::Uuid::parse_str(value)
        .is_ok_and(|id| id.get_version_num() == 4 && id.to_string() == value)
}

fn operation(args: &Args) -> Answer<TeamOperation> {
    let op = TeamOperation::from_args(args)?;
    if let TeamOperation::Complete { lease, .. } | TeamOperation::Relinquish { lease, .. } = &op
        && !v4(lease)
    {
        return Err("Invalid device lease".into());
    }
    Ok(op)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope<T> {
    version: u8,
    result: T,
}

// Deserialize directly into the requested operation's DTO so duplicate keys
// are rejected before JSON object construction could discard them.
fn payload<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> Answer<T> {
    let reply: Envelope<T> = serde_json::from_slice(bytes).map_err(|_| INVALID)?;
    if reply.version != 1 {
        return Err(INVALID.into());
    }
    Ok(reply.result)
}

fn decode(operation: &str, bytes: &[u8], secret: &str) -> Answer {
    let reply = match operation {
        "health" => {
            let health: TeamHealth = serde_json::from_slice(bytes).map_err(|_| INVALID)?;
            let mut capabilities = std::collections::BTreeSet::new();
            if health.capabilities.len() > 64
                || !health.capabilities.iter().all(|s| {
                    !s.is_empty()
                        && s.len() <= 40
                        && s.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')
                        && capabilities.insert(s)
                })
            {
                return Err(INVALID.into());
            }
            TeamResult::Health(health)
        }
        "tasks" => TeamResult::Tasks(payload(bytes)?),
        "reviews" => TeamResult::Reviews(payload(bytes)?),
        "lease" => {
            let lease: TeamLease = payload(bytes)?;
            if !v4(&lease.lease) {
                return Err(INVALID.into());
            }
            TeamResult::Lease(lease)
        }
        "relinquish" => TeamResult::Relinquish(payload(bytes)?),
        "claim" | "complete" | "decide" => TeamResult::Acknowledged(payload(bytes)?),
        "post_create" => TeamResult::Created(payload(bytes)?),
        "post_list" => TeamResult::PostList(payload(bytes)?),
        "post_edit" | "post_confirm" | "post_decide" | "post_receipt" => {
            TeamResult::Changed(payload(bytes)?)
        }
        _ => return Err(INVALID.into()),
    };
    // Structs also deserialize from positional arrays. Require the exact
    // named wire shape, then scan decoded text for escaped credentials.
    let wire: Value = serde_json::from_slice(bytes).map_err(|_| INVALID)?;
    let result = serde_json::to_value(reply).map_err(|_| INVALID)?;
    let expected = if operation == "health" {
        &wire
    } else {
        &wire["result"]
    };
    if &result != expected || (!secret.is_empty() && result.to_string().contains(secret)) {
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
    call_checked(device, secret, args, cert)
        .await
        .map_err(|fault| match fault.code {
            FaultCode::InvalidCertificate => "Invalid pinned team certificate".into(),
            FaultCode::InvalidCredential => "Invalid team enrollment".into(),
            FaultCode::Denied => "Team permission denied".into(),
            FaultCode::Offline => OFFLINE.into(),
            FaultCode::InvalidResponse => INVALID.into(),
            _ => fault.message,
        })
}

fn remote_fault(status: StatusCode, bytes: &[u8], secret: &str) -> Fault {
    use FaultCode::*;
    // Only relay a reviewed message, a code valid for this HTTP outcome,
    // and a canonical v4 correlation. Never include a server diagnostic.
    if bytes.iter().find(|b| !b.is_ascii_whitespace()) == Some(&b'{')
        && let Ok(fault) = serde_json::from_slice::<Fault>(bytes)
        && fault.correlation != secret
        && matches!(
            (status, fault.code),
            (StatusCode::UNAUTHORIZED, InvalidCredential)
                | (StatusCode::FORBIDDEN, Denied | BrowserDisabled)
                | (
                    StatusCode::CONFLICT,
                    ClaimRequired | LeaseBusy | StaleLease | RefreshRequired
                )
                | (StatusCode::TOO_MANY_REQUESTS, Busy)
                | (StatusCode::NOT_FOUND, UnknownAction)
                | (StatusCode::METHOD_NOT_ALLOWED, UseGet)
                | (StatusCode::UNPROCESSABLE_ENTITY, InvalidFields)
                | (
                    StatusCode::BAD_REQUEST
                        | StatusCode::UNSUPPORTED_MEDIA_TYPE
                        | StatusCode::UNPROCESSABLE_ENTITY
                        | StatusCode::PAYLOAD_TOO_LARGE,
                    InvalidBody
                )
                | (StatusCode::INTERNAL_SERVER_ERROR, InvalidResponse)
        )
    {
        return fault;
    }
    Fault::new(InvalidResponse)
}

pub async fn call_checked(
    device: &str,
    secret: &str,
    args: &Args,
    cert: &[u8],
) -> Result<Value, Fault> {
    let typed = operation(args)?;
    let operation = typed.name();
    let payload = typed.body()?;
    if operation != "health" && (!v4(device) || !v4(secret)) {
        return Err(Fault::new(FaultCode::InvalidCredential));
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
    let status = response.status();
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
    if status != StatusCode::OK {
        return Err(remote_fault(status, &bytes, secret));
    }
    decode(operation, &bytes, secret).map_err(Fault::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn fault_uses_reviewed_message_and_preserves_safe_correlation() {
        let denied = Fault::new(FaultCode::Denied);
        let raw = serde_json::to_vec(&denied).unwrap();
        assert_eq!(remote_fault(StatusCode::FORBIDDEN, &raw, "secret"), denied);
        let conflict = Fault::new(FaultCode::StaleLease);
        assert_eq!(
            remote_fault(
                StatusCode::CONFLICT,
                &serde_json::to_vec(&conflict).unwrap(),
                "secret"
            ),
            conflict
        );
        let mut leaked = denied.clone();
        leaked.message = "private diagnostic".to_owned();
        for invalid in [
            remote_fault(StatusCode::CONFLICT, &raw, "secret"),
            remote_fault(StatusCode::FORBIDDEN, &raw, &denied.correlation),
            remote_fault(
                StatusCode::FORBIDDEN,
                &serde_json::to_vec(&leaked).unwrap(),
                "secret",
            ),
            remote_fault(StatusCode::FORBIDDEN, b"private diagnostic", "secret"),
        ] {
            assert_eq!(invalid.code, FaultCode::InvalidResponse);
            assert_ne!(invalid.correlation, denied.correlation);
            assert!(!invalid.message.contains("private"));
        }
    }

    #[test]
    fn typed_envelopes_reject_duplicates_positional_fields_and_credential_echoes() {
        for (operation, raw) in [
            ("claim", r#"{"version":1,"result":{"ok":true,"ok":true}}"#),
            (
                "post_create",
                r#"{"version":1,"result":{"id":"pr\u0069vate"}}"#,
            ),
            ("post_create", r#"{"version":1,"result":["id"]}"#),
            (
                "post_create",
                r#"{"version":1,"result":{"id":"id","workspace":"extra"}}"#,
            ),
            (
                "reviews",
                r#"{"version":1,"result":[{"id":"id","agent":"a","task":"t","text":"ok","destination":"d","fingerprint":"f","expires":123,"runtime":"demo","input":"forbidden"}]}"#,
            ),
            (
                "health",
                r#"{"version":1,"transport":"loopback","capabilities":["tasks","tasks"]}"#,
            ),
            (
                "health",
                r#"{"version":1,"transport":"loopback","capabilities":["tasks"],"other":"extra"}"#,
            ),
            (
                "health",
                r#"{"version":1,"transport":"loopback","capabilities":["private"]}"#,
            ),
        ] {
            assert_eq!(
                decode(operation, raw.as_bytes(), "private").unwrap_err(),
                INVALID
            );
        }
        let health =
            json!({"version":1,"transport":"loopback","capabilities":["tasks","post_list"]});
        assert_eq!(
            decode("health", &serde_json::to_vec(&health).unwrap(), "").unwrap(),
            health
        );
    }
    #[test]
    fn allowlisted_operation_and_field_validation() {
        let mut args = Args::from([
            ("operation".into(), "claim".into()),
            ("task".into(), "T1".into()),
        ]);
        assert_eq!(
            operation(&args).unwrap().body().unwrap(),
            br#"{"task":"T1"}"#
        );
        for op in [
            "../tasks",
            "tasks?debug=1",
            "https://example.invalid",
            "start",
            "grant",
        ] {
            args.insert("operation".into(), op.into());
            assert!(operation(&args).is_err());
        }
        args.insert("operation".into(), "claim".into());
        for key in ["actor", "workspace", "device", "secret", "url", "proxy"] {
            args.insert(key.into(), "value".into());
            assert!(operation(&args).is_err());
            args.remove(key);
        }
        args.insert("operation".into(), "complete".into());
        assert!(operation(&args).is_err());
        args.insert("lease".into(), "bad".into());
        assert!(operation(&args).is_err());
        args.remove("lease");
        args.insert("operation".into(), "claim".into());
        args.insert("task".into(), "x\n".repeat(3000));
        assert!(operation(&args).unwrap().body().is_err());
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
