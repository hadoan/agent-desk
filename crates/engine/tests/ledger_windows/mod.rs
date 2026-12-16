use super::*;
use std::sync::atomic::{AtomicI64, Ordering};

const FEBRUARY: i64 = 31 * 86_400;

async fn readers(ledger: Value, clock: fn() -> i64) -> Answer<(tempfile::TempDir, Desk, Desk)> {
    let root = tempfile::tempdir().unwrap();
    let full = Desk::at(root.path().to_owned(), clock).await?;
    full.call(request("lab", "init", json!({"template":"demo"})))
        .await?;
    seed(&root, |snapshot| {
        snapshot["ledger"] = ledger;
        // Force row storage even when the ledger itself is tiny.
        let mut runs = (0..128)
            .map(|i| Run {
                id: format!("archive-{i}"),
                agent: "cto".into(),
                ..Default::default()
            })
            .collect::<Vec<_>>();
        runs.extend(["cpo", "cto", "cmo", "seo", "email", "x"].map(|agent| Run {
            id: format!("review-{agent}"),
            agent: agent.into(),
            status: "succeeded".into(),
            decision: "pending".into(),
            ..Default::default()
        }));
        snapshot["data"]["runs"] = json!(runs);
    })
    .await;
    full.call(request("lab", "pause-all", json!({}))).await?;
    let selective = Desk::at(root.path().to_owned(), clock).await?;
    Ok((root, selective, full))
}

async fn compare(selective: &Desk, full: &Desk, fields: Value) -> Answer {
    // Prime the complete projection at the window page size, including after
    // a rollover or write. The second reader only sees selective requests.
    state(full, json!({"page_size":"100"})).await?;
    let hits = state(full, json!({"view":"search","query":"review-"})).await?;
    assert_eq!(rows(&hits, "runs").len(), 6);
    let page = state(selective, fields.clone()).await?;
    assert_eq!(page, state(full, fields.clone()).await?, "{fields}");
    assert_eq!(page["spend"]["workspace"], hits["spend"]["workspace"]);
    Ok(page)
}

fn detail(agent: &str) -> Value {
    json!({"view":"run", "record":format!("review-{agent}")})
}

#[tokio::test]
async fn activity_and_run_spending_roll_over_and_reconcile_prior_holds() -> Answer<()> {
    static NOW: AtomicI64 = AtomicI64::new(FEBRUARY - 1);
    let ledger = json!({
        "currency":"EUR",
        "workspace":{"monthly":500,"per_run":100,"alert_percent":80},
        "roles":{
            "cmo":{"monthly":120,"per_run":80,"alert_percent":35},
            "x":{"monthly":75,"per_run":10,"alert_percent":90}
        },
        "entries":{
            "old":{"agent":"cpo","bound":71,"month":"1969-12","charge":{"Settled":72}},
            "released":{"agent":"seo","bound":45,"month":"1970-01","charge":{"Released":"cancelled"}},
            "unknown":{"agent":"cmo","bound":30,"month":"1969-12","charge":"Unknown"},
            "reserved":{"agent":"cmo","bound":15,"month":"1970-01","charge":"Reserved"},
            "over":{"agent":"cto","bound":27,"month":"1970-01","charge":{"Settled":29}}
        }
    });
    let (_root, reader, full) = readers(ledger, || NOW.load(Ordering::Relaxed)).await?;
    let activity = json!({"view":"activity"});
    let jan = compare(&reader, &full, activity.clone()).await?;
    let spend = &jan["spend"];
    assert_eq!(spend["month"], "1970-01");
    assert_eq!(spend["roles"], json!({}));
    assert_eq!(spend["workspace"]["known"], "29");
    assert_eq!(spend["workspace"]["held"], "45");
    assert_eq!(spend["workspace"]["unknown"], "1");
    assert!(spend["workspace"]["spent"].is_null());
    assert_eq!(spend["workspace"]["exceeded_bound"], true);
    let jan_run = compare(&reader, &full, detail("cto")).await?;
    assert_eq!(jan_run["spend"]["roles"]["cto"]["exceeded_bound"], true);

    // The generation must change without any write, even for the same ID.
    NOW.store(FEBRUARY, Ordering::Relaxed);
    let feb_run = compare(&reader, &full, detail("cto")).await?;
    assert_ne!(jan_run["window"]["token"], feb_run["window"]["token"]);
    let feb = compare(&reader, &full, activity).await?;
    assert_eq!(feb["spend"]["month"], "1970-02");
    assert_eq!(feb["spend"]["workspace"]["known"], "0");
    assert_eq!(feb["spend"]["workspace"]["held"], "45");
    assert_eq!(feb["spend"]["paused"], false);
    // Historical and released entries still establish role membership. A
    // run without a ledger entry or custom limits must not invent a role.
    for agent in ["cto", "cpo", "seo"] {
        let page = compare(&reader, &full, detail(agent)).await?;
        let role = &page["spend"]["roles"][agent];
        assert_eq!(role["known"], "0");
        assert_eq!(role["held"], "0");
        assert_eq!(role["exceeded_bound"], false);
        assert_eq!(role["effective_remaining"], "455");
    }
    let absent = compare(&reader, &full, detail("email")).await?;
    assert_eq!(absent["spend"]["roles"], json!({}));
    let unused = compare(&reader, &full, detail("x")).await?;
    assert_eq!(unused["spend"]["roles"]["x"]["effective_remaining"], "75");
    let held = compare(&reader, &full, detail("cmo")).await?;
    let role = &held["spend"]["roles"]["cmo"];
    assert_eq!(role["alert"], true);
    assert_eq!(role["effective_remaining"], "75");
    assert_eq!(role["effective_per_run"], "80");

    // A prior-month settlement removes the outstanding liability without
    // moving its cost or breach into the current month.
    full.call(request(
        "lab",
        "spend-settle",
        json!({"currency":"EUR","run":"unknown","actual":"33"}),
    ))
    .await?;
    let settled = compare(&reader, &full, detail("cmo")).await?;
    assert_eq!(settled["spend"]["workspace"]["spent"], "0");
    assert_eq!(settled["spend"]["workspace"]["held"], "15");
    assert_eq!(settled["spend"]["workspace"]["exceeded_bound"], false);
    full.call(request(
        "lab",
        "spend-release",
        json!({"run":"reserved","reason":"cancelled"}),
    ))
    .await?;
    let released = compare(&reader, &full, detail("cmo")).await?;
    assert_eq!(released["spend"]["workspace"]["held"], "0");
    assert_eq!(
        released["spend"]["roles"]["cmo"]["effective_remaining"],
        "120"
    );
    Ok(())
}

#[tokio::test]
async fn activity_and_run_keep_unsigned_amounts_and_wide_totals_exact() -> Answer<()> {
    let max = u64::MAX;
    let ledger = json!({
        "currency":"EUR",
        "workspace":{"monthly":max,"per_run":max,"alert_percent":80},
        "roles":{},
        "entries":{
            "bill":{"agent":"cpo","bound":max - 1,"month":"1970-02","charge":{"Settled":max}},
            "second":{"agent":"cpo","bound":2,"month":"1970-02","charge":{"Settled":2}},
            "carry":{"agent":"cto","bound":max - 2,"month":"1970-01","charge":"Unknown"}
        }
    });
    let (_root, reader, full) = readers(ledger, || FEBRUARY).await?;
    let total = (u128::from(max) + 2).to_string();
    for fields in [json!({"view":"activity"}), detail("cpo"), detail("cto")] {
        let page = compare(&reader, &full, fields).await?;
        let workspace = &page["spend"]["workspace"];
        assert_eq!(workspace["known"], total);
        assert_eq!(workspace["held"], (max - 2).to_string());
        assert_eq!(workspace["remaining"], "0");
        assert_eq!(workspace["exceeded_bound"], true);
        assert_eq!(workspace["paused"], true);
    }
    Ok(())
}
