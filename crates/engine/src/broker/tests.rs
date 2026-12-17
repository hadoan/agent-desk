use super::*;
#[test]
fn all_workspace_contracts_have_a_broker_route() {
    for spec in Action::SPECS {
        let a = spec.name.parse::<Action>().unwrap();
        assert_eq!(
            allowed(a),
            !a.desktop_only() && a != Action::WorkerStart,
            "{}",
            spec.name
        );
    }
}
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

#[test]
fn validate_correlated_results_before_delivery() {
    let id = uid();
    let pending = Pending::Command(Expected::for_command(&DeskCommand::PauseAll {}));
    let frame = |body| Frame {
        version: 1,
        id: id.clone(),
        body,
    };
    let ok = frame(Ok(json!({"ok":true})));
    assert!(pending.receive(&id, ok).is_ok());
    for bad in [
        json!({"ok":false}),
        json!([true]),
        json!({"ok":true,"actor":"owner"}),
        json!({"id":"other"}),
    ] {
        assert!(pending.receive(&id, frame(Ok(bad))).is_err());
    }
    assert!(
        pending
            .receive(&uid(), frame(Ok(json!({"ok":true}))))
            .is_err()
    );
    let fault = Fault::new(FaultCode::Conflict);
    let response = pending.receive(&id, frame(Err(fault.clone())));
    assert!(matches!(response, Err(e) if e==fault));
    assert!(Pending::Tick.decode(json!("unknown")).is_err());
    assert!(Pending::Drained.decode(json!({})).is_err());
}
