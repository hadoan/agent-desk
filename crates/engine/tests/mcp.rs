use contracts::Request;
use engine::{Answer, Desk};
use serde_json::{Value, json};
async fn cmd(d: &Desk, name: &str, a: Value) -> Answer {
    d.call(Request {
        workspace: "one".into(),
        action: name.into(),
        args: serde_json::from_value(a).unwrap(),
    })
    .await
}
#[tokio::test]
async fn echo_requires_admin_profile_scope_and_exact_confirmation() -> Answer<()> {
    let root = tempfile::tempdir().unwrap();
    let desk = Desk::at(root.path().to_owned(), || 1770000000).await?;
    cmd(&desk, "init", json!({"template":"demo"})).await?;
    let file = root.path().join("mcp-one.json");
    let profile = json!({"name":"fixture","domain":"echo.example.invalid"});
    let input = json!({"task":"DEMO-1","text":"hello"});
    assert!(cmd(&desk, "mcp-preview", input.clone()).await.is_err());
    for bad in [
        "127.0.0.1",
        "example.invalid/path",
        "sample.local",
        "bad@echo.example.invalid",
        "echo.example.invalid:42",
        "localhost",
    ] {
        std::fs::write(&file, json!({"name":"invalid","domain":bad}).to_string()).unwrap();
        assert!(cmd(&desk, "mcp-profile", json!({})).await.is_err());
    }
    std::fs::write(&file, profile.to_string()).unwrap();
    let p = cmd(&desk, "mcp-preview", input.clone()).await?;
    assert_eq!(p["endpoint"], "https://echo.example.invalid/mcp");
    assert_eq!(p["agent"], "cpo");
    let mut invoke = json!({"task":"DEMO-1","text":"edited","confirm":"invoke-echo","expires":p["expires"],"fingerprint":p["fingerprint"]});
    assert!(
        cmd(&desk, "mcp-echo", invoke.clone())
            .await
            .unwrap_err()
            .contains("stale")
    );
    invoke["text"] = json!("hello");
    std::fs::write(
        &file,
        json!({"name":"changed","domain":"echo.example.invalid"}).to_string(),
    )
    .unwrap();
    assert!(
        cmd(&desk, "mcp-echo", invoke.clone())
            .await
            .unwrap_err()
            .contains("stale")
    );
    std::fs::write(&file, profile.to_string()).unwrap();
    cmd(
        &desk,
        "permission",
        json!({"scope":"task","id":"DEMO-1","capability":"MCP echo","allow":"false","version":"0"}),
    )
    .await?;
    assert!(
        cmd(&desk, "mcp-echo", invoke)
            .await
            .unwrap_err()
            .contains("denied")
    );
    assert_eq!(
        cmd(&desk, "state", json!({})).await?["toolReceipts"],
        json!({})
    );
    Ok(())
}
