#[test]
fn domain_has_no_transport_or_database_dependencies() {
    for source in [
        include_str!("../src/domain.rs"),
        include_str!("../../planning/src/workflow.rs"),
        include_str!("../../planning/src/recurrence.rs"),
        include_str!("../../planning/src/marketing.rs"),
    ] {
        for banned in [
            "tauri::",
            "sqlx::",
            "reqwest::",
            "std::process",
            "std::fs",
            "Utc::now",
            "SystemTime::now",
            "tokio::",
        ] {
            assert!(!source.contains(banned), "unexpected dependency {banned}");
        }
    }
    for source in [
        include_str!("../../../apps/cli/src/main.rs"),
        include_str!("../../../apps/desktop/src-tauri/src/main.rs"),
        include_str!("../../../apps/team-server/src/service.rs"),
    ] {
        assert!(!source.contains("sqlx::"));
    }
}
#[test]
fn command_scope() {
    let cap: serde_json::Value = serde_json::from_str(include_str!(
        "../../../apps/desktop/src-tauri/capabilities/main.json"
    ))
    .unwrap();
    assert_eq!(cap["windows"], serde_json::json!(["main"]));
    assert_eq!(cap["permissions"], serde_json::json!(["allow-desk"]));
    assert!(cap.get("remote").is_none());
    assert!(include_str!("../../../apps/desktop/src-tauri/build.rs").contains("AppManifest"));
}
