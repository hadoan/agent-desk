use contracts::Request;
use engine::{Answer, Desk};
use serde_json::{Value, json};
use std::fs;

async fn call(d: &Desk, action: &str, args: Value) -> Answer {
    d.call(Request {
        workspace: "local".into(),
        action: action.into(),
        args: serde_json::from_value(args).unwrap(),
    })
    .await
    .map_err(|message| format!("{action} failed: {message}"))
}

#[tokio::test]
async fn preset_folder_and_archive_keep_independent_origins_across_restart_and_restore()
-> Answer<()> {
    let root = tempfile::tempdir().unwrap();
    let d = Desk::at(root.path().to_owned(), || 100).await?;
    call(&d, "init", json!({"template":"marketing"})).await?;
    let before = call(&d, "state", json!({})).await?;
    let agent = before["agents"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["kind"] == "agent" && a["skill"] != "brief")
        .unwrap();
    let preset = before["skills"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == agent["skill"])
        .unwrap();
    let id = preset["id"].as_str().unwrap();
    let digest = preset["digest"].as_str().unwrap();
    let package = adapters::skills::author(preset["text"].as_str().unwrap())?;
    let folder = package.export(root.path())?;
    let archive = package.archive(root.path())?;
    call(&d, "skill", json!({"id":"folder-copy","path":folder})).await?;
    call(&d, "skill", json!({"id":"archive-copy","archive":archive})).await?;
    call(
        &d,
        "task",
        json!({"id":"synthetic","title":"Check synthetic evidence"}),
    )
    .await?;
    call(&d, "claim", json!({"task":"synthetic","agent":agent["id"]})).await?;
    let run = call(
        &d,
        "start",
        json!({"task":"synthetic","agent":agent["id"],"key":"scope"}),
    )
    .await?["id"]
        .clone();
    let current = call(&d, "state", json!({})).await?;
    let shared = &current["manifests"][digest];
    assert_eq!(shared["trust"], "unreviewed");
    assert_eq!(shared["sources"][id]["trust"], "built-in");
    assert_eq!(shared["sources"][id]["origin"]["preset"], id);
    for (alias, field, path) in [
        ("folder-copy", "folder", folder),
        ("archive-copy", "archive", archive),
    ] {
        assert_eq!(shared["sources"][alias]["origin"][field], json!(path));
        assert_eq!(shared["sources"][alias]["trust"], "unreviewed");
        let revision = current["skills"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["id"] == alias)
            .unwrap();
        assert_eq!(revision["reviewed"], false);
        assert_eq!(revision["digest"], digest);
    }
    let backup = call(&d, "backup", json!({})).await?;
    let path = backup["path"].as_str().unwrap();
    let mut snapshot: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    assert_eq!(
        snapshot[3].as_array().unwrap().len(),
        before["manifests"].as_object().unwrap().len()
    );
    // Load the same backup through the normalized writer.
    let task = snapshot[2]["data"]["tasks"][0].clone();
    let tasks = snapshot[2]["data"]["tasks"].as_array_mut().unwrap();
    for i in 0..130 {
        let mut next = task.clone();
        next["id"] = json!(format!("example-{i}"));
        tasks.push(next);
    }
    fs::write(path, snapshot.to_string()).unwrap();
    call(&d, "restore", json!({"id":backup["id"],"confirm":"local"})).await?;
    drop(d);
    let d = Desk::at(root.path().to_owned(), || 101).await?;
    let detail = call(&d, "state", json!({"view":"run","record":run})).await?;
    assert_eq!(detail["manifests"], json!({}));
    assert_eq!(detail["skillBindings"][run.as_str().unwrap()], id);
    assert_eq!(detail["skills"], json!([preset]));
    let restored = call(&d, "state", json!({})).await?;
    assert_eq!(restored["manifests"][digest], *shared);
    let page = call(&d, "state", json!({"view":"skills","query":"archive-copy"})).await?;
    assert_eq!(page["window"]["total"], 1);
    assert_eq!(page["manifests"], json!({}));
    // The old layout recorded a single preset origin for all three IDs.
    // Recover no trust from that ambiguous evidence, even after a new import.
    snapshot[2]["manifests"][digest] = before["manifests"][digest].clone();
    fs::write(path, snapshot.to_string()).unwrap();
    call(&d, "restore", json!({"id":backup["id"],"confirm":"local"})).await?;
    let legacy = call(&d, "state", json!({})).await?;
    assert_eq!(legacy["manifests"][digest]["sources"], json!({}));
    assert_eq!(legacy["manifests"][digest]["trust"], "unreviewed");
    assert!(
        legacy["manifests"][digest]["origin"]
            .get("preset")
            .is_none()
    );
    // At this page size the manifest and the owning skills cannot be
    // visible together. The engine resolves uncertainty before slicing.
    let mut fields = json!({"page_size":"5"});
    let mut seen = false;
    loop {
        let part = call(&d, "state", fields.clone()).await?;
        if let Some(record) = part["manifests"].get(digest) {
            assert_eq!(part["skills"], json!([]));
            assert_eq!(record["sources"], json!({}));
            assert_eq!(record["trust"], "unreviewed");
            seen = true;
        }
        if part["page"]["next"].is_null() {
            break;
        }
        fields["cursor"] = part["page"]["next"].clone();
    }
    assert!(seen);
    call(&d, "skill", json!({"id":"new-copy","text":preset["text"]})).await?;
    let latest = call(&d, "state", json!({})).await?;
    let sources = &latest["manifests"][digest]["sources"];
    assert_eq!(sources.as_object().unwrap().len(), 1);
    assert_eq!(sources["new-copy"]["trust"], "unreviewed");
    Ok(())
}
