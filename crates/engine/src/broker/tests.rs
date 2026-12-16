use super::*;
#[tokio::test]
async fn reject_bad_frames_and_unknown_actions() {
    for bytes in [
        json!({"version":2,"id":uid(),"body":"TickAll"}),
        json!({"version":1,"id":uid(),"body":"TickAll","actor":"owner"}),
        json!({"version":1,"id":uid(),"body":{"Call":{"workspace":"demo","action":"state","args":{},"actor":"owner"}}}),
        json!({"version":1,"id":uid(),"body":{"Call":{"workspace":"demo","action":"state","args":{"actor":"owner"}}}}),
        json!({"version":1,"id":uid(),"body":{"Call":{"workspace":"demo","action":"task","args":{"id":"a"}}}}),
        json!({"version":1,"id":uid(),"body":"Shell"}),
    ] {
        let body = bytes.to_string();
        let data = [&(body.len() as u32).to_be_bytes()[..], body.as_bytes()].concat();
        assert!(
            read::<Operation>(&mut data.as_slice(), REQUEST)
                .await
                .is_err()
        );
    }
    assert!(
        read::<Operation>(&mut u32::MAX.to_be_bytes().as_slice(), REQUEST)
            .await
            .is_err()
    );
    assert!(!allowed(Action::WorkerStart));
    assert!("shell".parse::<Action>().is_err());
}
#[tokio::test]
async fn verify_both_peer_identities_and_first_instance() {
    let name = format!(r"\\.\pipe\desk-test-{}", uid());
    let user = identity::sid(std::process::id()).unwrap();
    let pipe = identity::bind(&name, &user, true).unwrap();
    assert!(identity::bind(&name, &user, true).is_err());
    let client = ClientOptions::new()
        .security_qos_flags(0)
        .open(&name)
        .unwrap();
    pipe.connect().await.unwrap();
    identity::verify(&pipe, true, &user).unwrap();
    identity::verify(&client, false, &user).unwrap();
    assert!(identity::verify(&pipe, true, "S-1-0-0").is_err());
    assert!(identity::verify(&client, false, "S-1-0-0").is_err());
}
