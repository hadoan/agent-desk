//! Synthetic local evidence only. No account or publisher is involved.
use contracts::Request;
use engine::Desk;
use serde_json::Value;
use std::sync::atomic::{AtomicI64, Ordering};
const DAY: i64 = 86400;
const NOW: i64 = 1_800_000_000;
static CLOCK: AtomicI64 = AtomicI64::new(NOW - 30 * DAY);
fn request(action: &str, fields: &[(&str, &str)]) -> Request {
    Request {
        workspace: "pilot".into(),
        action: action.into(),
        args: fields
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
    }
}
async fn deliver(db: &Desk, time: i64, delay: i64, measurements: &[(&str, &str)]) -> Value {
    CLOCK.store(time - delay - 2, Ordering::Relaxed);
    let id = db
        .call(request(
            "post_create",
            &[
                ("title", "Fixture"),
                ("copy", "Observed behavior"),
                ("evidence", "Local check"),
                ("destination", "Manual handoff"),
            ],
        ))
        .await
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    CLOCK.store(time - delay - 1, Ordering::Relaxed);
    let pending = db
        .call(request(
            "post_confirm",
            &[("id", &id), ("live", "Confirmed by test owner")],
        ))
        .await
        .unwrap();
    let fingerprint = pending["fingerprint"].as_str().unwrap();
    CLOCK.store(time - 1, Ordering::Relaxed);
    db.call(request(
        "post_decide",
        &[
            ("id", &id),
            ("fingerprint", fingerprint),
            ("decision", "approve"),
        ],
    ))
    .await
    .unwrap();
    CLOCK.store(time, Ordering::Relaxed);
    let mut args = vec![
        ("id", id.as_str()),
        ("fingerprint", fingerprint),
        ("receipt", id.as_str()),
    ];
    args.extend_from_slice(measurements);
    db.call(request("post_receipt", &args)).await.unwrap()
}
#[tokio::test]
async fn observed_windows_unknowns_and_corrections() {
    let temp = tempfile::tempdir().unwrap();
    let db = Desk::at(temp.path().into(), || CLOCK.load(Ordering::Relaxed))
        .await
        .unwrap();
    db.call(request("init", &[("template", "existing")]))
        .await
        .unwrap();
    let report = request("post_report", &[]);
    let empty = db.call(report.clone()).await.unwrap();
    assert_eq!(empty["previous"]["deliveries"], 0);
    assert!(empty["previous"]["qualified"].is_null());
    assert!(empty["delta"]["qualified"].is_null());
    deliver(&db, NOW - 28 * DAY, 180, &[("qualified", "999")]).await;
    deliver(
        &db,
        NOW - 14 * DAY,
        90,
        &[
            ("prepared_minutes", "42"),
            ("review_minutes", "8"),
            ("corrections", "2"),
            ("qualified", "0"),
        ],
    )
    .await;
    deliver(
        &db,
        NOW - 9 * DAY,
        30,
        &[
            ("prepared_minutes", "20"),
            ("review_minutes", "4"),
            ("corrections", "0"),
            ("qualified", "1"),
        ],
    )
    .await;
    let last = deliver(
        &db,
        NOW,
        10,
        &[
            ("prepared_minutes", "10"),
            ("review_minutes", "3"),
            ("corrections", "1"),
        ],
    )
    .await;
    let events = db.call(request("history", &[])).await.unwrap();
    let initial = db.call(report.clone()).await.unwrap();
    assert_eq!(db.call(request("history", &[])).await.unwrap(), events);
    assert_eq!(initial["previous"]["deliveries"], 1);
    assert_eq!(initial["current"]["deliveries"], 2);
    assert_eq!(initial["previous"]["qualified"], 0);
    assert_eq!(initial["current"]["coverage"]["qualified"], 1);
    assert!(initial["current"]["qualified"].is_null());
    assert!(initial["delta"]["qualified"].is_null());
    for (field, delta) in [
        ("prepared_minutes", -12),
        ("review_minutes", -1),
        ("corrections", -1),
        ("approval_seconds", -50),
    ] {
        assert_eq!(initial["delta"][field], delta)
    }
    assert_eq!(initial["mean_delta"]["approval_seconds"], -70.0);
    let fix = request(
        "post_metrics",
        &[
            ("id", last["id"].as_str().unwrap()),
            ("fingerprint", last["fingerprint"].as_str().unwrap()),
            ("measurement_version", "0"),
            ("qualified", "3"),
        ],
    );
    assert!(db.as_member(fix.clone(), "cmo").await.is_err());
    for (k, v) in [
        ("fingerprint", "stale"),
        ("measurement_version", "9"),
        ("qualified", "-1"),
    ] {
        let mut bad = fix.clone();
        bad.args.insert(k.into(), v.into());
        assert!(db.call(bad).await.is_err());
    }
    db.call(fix.clone()).await.unwrap();
    drop(db);
    let restored = Desk::at(temp.path().into(), || CLOCK.load(Ordering::Relaxed))
        .await
        .unwrap();
    assert!(restored.call(fix).await.is_err());
    let latest = restored.call(report).await.unwrap();
    assert_eq!(latest["current"]["qualified"], 4);
    assert_eq!(latest["delta"]["qualified"], 4);
    assert_eq!(latest["current"]["mean"]["qualified"], 2.0);
    let state = restored.call(request("state", &[])).await.unwrap();
    let delivery = &state["board"]["posts"][3];
    assert_eq!(delivery["fingerprint"], last["fingerprint"]);
    assert_eq!(delivery["status"], "delivered");
    assert_eq!(delivery["measurements"][0]["actor"], "owner");
    assert!(delivery["measurements"][0]["previous"]["qualified"].is_null());
}
