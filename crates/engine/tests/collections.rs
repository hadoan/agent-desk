//! A full owner projection at the same revision is the reference for each
//! selective collection. Compare entire responses, including related metadata.
use contracts::{Note, Request};
use engine::{Answer, Desk};
use serde_json::{Value, json};
use sqlx::{SqlitePool, sqlite::SqliteConnectOptions};
use tempfile::TempDir;

fn request(action: &str, fields: Value) -> Request {
    Request {
        workspace: "lab".into(),
        action: action.into(),
        args: serde_json::from_value(fields).unwrap(),
    }
}

async fn open(root: &TempDir) -> Answer<Desk> {
    Desk::at(root.path().to_owned(), || 1770000000).await
}

async fn state(d: &Desk, fields: Value) -> Answer {
    d.call(request("state", fields)).await
}

struct Fixture {
    root: TempDir,
    writer: Desk,
    full: Desk,
    switching: Desk,
}

impl Fixture {
    async fn new() -> Answer<Self> {
        let root = tempfile::tempdir().unwrap();
        let writer = open(&root).await?;
        writer
            .call(request("init", json!({"template":"demo"})))
            .await?;
        let steps = json!([{"id":"gate","actor":"owner","title":"Review","gate":true}]);
        for label in ["ĐIỆN · Büro", "Unrelated"] {
            writer
                .call(request(
                    "flow_create",
                    json!({"name":label,"steps":steps.to_string()}),
                ))
                .await?;
            writer.call(request("post_create",json!({
                "title":label,"copy":"Draft","destination":"Manual","evidence":"Synthetic report"
            }))).await?;
        }
        for (command, args) in [
            (
                "agent",
                json!({"id":"reviewer","name":"Human","kind":"human","status":"active","goal":"private goal"}),
            ),
            ("grant", json!({"id":"reviewer","role":"reviewer"})),
            (
                "permission",
                json!({"scope":"agent","id":"cto","capability":"Shared memory","version":"0","allow":"false"}),
            ),
            (
                "task",
                json!({"id":"other","title":"private task title","criteria":"private criteria"}),
            ),
            (
                "schedule",
                json!({"id":"morning","agent":"cpo","task":"DEMO-1","time":"09:00","zone":"UTC","rule":"daily","enabled":"true"}),
            ),
            (
                "spend-config",
                json!({"currency":"EUR","monthly":"1000","per_run":"100"}),
            ),
            (
                "spend-config",
                json!({"currency":"EUR","monthly":"200","per_run":"50","agent":"cpo"}),
            ),
            (
                "spend-reserve",
                json!({"run":"open","agent":"cpo","currency":"EUR","bound":"30"}),
            ),
            (
                "spend-reserve",
                json!({"run":"closed","agent":"cto","currency":"EUR","bound":"75"}),
            ),
            (
                "spend-release",
                json!({"run":"closed","reason":"cancelled"}),
            ),
            (
                "skill",
                json!({"id":"brief","text":"---\nname: evidence\ndescription: Check sources\n---\nCheck ĐIỆN."}),
            ),
        ] {
            writer.call(request(command, args)).await?;
        }
        let skills = &state(&writer, json!({})).await?["skills"];
        writer
            .call(request(
                "review-skill",
                json!({"id":"brief","digest":skills[1]["digest"]}),
            ))
            .await?;
        writer
            .call(request(
                "restore-skill",
                json!({
                    "id":"brief","digest":skills[0]["digest"],"confirm":"restore-snapshot"
                }),
            ))
            .await?;
        // Simulate older material from before credential checks. The budget
        // command performs a real layout migration and advances the generation.
        let db = SqlitePool::connect_with(
            SqliteConnectOptions::new().filename(root.path().join("desk.sqlite")),
        )
        .await
        .unwrap();
        let raw: String = sqlx::query_scalar("SELECT snapshot FROM spaces WHERE slug='lab'")
            .fetch_one(&db)
            .await
            .unwrap();
        let mut snapshot: Value = serde_json::from_str(&raw).unwrap();
        let notes: Vec<_> = (0..157)
            .map(|i| Note {
                id: match i {
                    2 => "password=legacy-secret".into(),
                    _ => format!("memo-{i}"),
                },
                text: match i {
                    0 => "api_key=legacy-secret",
                    1 => "deleted observation",
                    3..=56 => "ĐIỆN · Büro",
                    _ => "Normal observation",
                }
                .into(),
                scope: "private".into(),
                source: "Example source".into(),
                status: if i == 1 { "deleted" } else { "active" }.into(),
                pinned: matches!(i, 55 | 156),
                ..Default::default()
            })
            .collect();
        snapshot["data"]["notes"] = json!(notes);
        snapshot["data"]["runs"] = json!([
            contracts::Run {
                id: "older".into(),
                agent: "cpo".into(),
                created: 45,
                status: "succeeded".into(),
                ..Default::default()
            },
            contracts::Run {
                id: "newest".into(),
                agent: "cpo".into(),
                created: 44,
                status: "cancelled".into(),
                text: "private run body".into(),
                input: "private run input".into(),
                destination: "private destination".into(),
                ..Default::default()
            },
            contracts::Run {
                id: "unrelated".into(),
                agent: "cto".into(),
                status: "failed".into(),
                ..Default::default()
            },
        ]);
        snapshot["note_versions"] = json!({"memo-0":2,"memo-55":3,"password=legacy-secret":1});
        snapshot["review_dates"] =
            json!({"memo-0":"password=legacy-secret","memo-55":"2031-02-01"});
        snapshot["retention"] = json!({"memo-0":{"days":30,"until":1772592000},"memo-55":{"days":7,"until":1770604800}});
        snapshot["skill_checks"] = json!([{"id":"brief","digest":"candidate","run":"archive","base":"initial","input":"api_key=legacy-secret","expected":"Use citations","passed":true}]);
        snapshot["connections"]["cto"] =
            json!({"provider":"ollama","model":"offline","revision":"1"});
        sqlx::query("UPDATE spaces SET snapshot=? WHERE slug='lab'")
            .bind(snapshot.to_string())
            .execute(&db)
            .await
            .unwrap();
        writer
            .call(request("budget", json!({"limit":"500"})))
            .await?;
        let normalized: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM workspace_layout WHERE slug='lab')")
                .fetch_one(&db)
                .await
                .unwrap();
        assert!(normalized);
        db.close().await;
        let full = open(&root).await?;
        state(&full, json!({"page_size":"100"})).await?;
        let switching = open(&root).await?;
        Ok(Self {
            root,
            writer,
            full,
            switching,
        })
    }

    async fn compare(&self, fields: Value) -> Answer {
        let expected = state(&self.full, fields.clone()).await?;
        let cold = open(&self.root).await?;
        for d in [&cold, &self.switching] {
            let actual = state(d, fields.clone()).await?;
            assert!(!actual.to_string().contains("legacy-secret"));
            assert_eq!(actual, expected, "{fields}");
        }
        Ok(expected)
    }
}

#[tokio::test]
async fn scoped_board_and_skill_queries_keep_only_matching_history() -> Answer<()> {
    let f = Fixture::new().await?;
    for (scope, path) in [
        ("skills", "/skills"),
        ("outbox", "/board/posts"),
        ("workflows", "/board/flows"),
    ] {
        let all = f.compare(json!({"view":scope})).await?;
        assert_eq!(all["window"]["total"], 2);
        let one = f
            .compare(json!({"view":scope,"query":"điện","known":all["window"]["token"]}))
            .await?;
        assert_eq!(one["window"]["total"], 1);
        assert_eq!(one.pointer(path).unwrap().as_array().unwrap().len(), 1);
        assert_eq!(one["skillChecks"], json!([]));
        if scope == "skills" {
            assert_eq!(one["skills"][0]["reviewed"], false);
            assert_eq!(one["reviewedSkills"]["brief"].as_array().unwrap().len(), 2);
            assert_eq!(one["snapshotPins"]["brief"], all["skills"][0]["digest"]);
        } else {
            assert_eq!(one["reviewedSkills"], json!({}));
            assert_eq!(one["snapshotPins"], json!({}));
        }
        let empty = f
            .compare(json!({"view":scope,"query":"not-in-collection"}))
            .await?;
        assert_eq!(empty["window"]["total"], 0);
        assert_eq!(empty["reviewedSkills"], json!({}));
    }
    Ok(())
}

#[tokio::test]
async fn memory_pagination_masks_before_matching_and_note_details_keep_only_own_metadata()
-> Answer<()> {
    let f = Fixture::new().await?;
    let page = f.compare(json!({"view":"memory"})).await?;
    assert_eq!(page["window"]["total"], 155);
    assert_eq!(page["notes"][0]["id"], "memo-55");
    assert_eq!(page["notes"][1]["id"], "memo-156");
    for offset in ["50", "100", "150", "999"] {
        let rest = f.compare(json!({"view":"memory","offset":offset})).await?;
        assert_eq!(rest["window"]["total"], 155);
    }
    let last = f
        .compare(json!({"view":"memory","query":"BÜRO","offset":"50"}))
        .await?;
    assert_eq!(last["window"]["total"], 54);
    assert_eq!(last["notes"].as_array().unwrap().len(), 4);
    for query in ["legacy-secret", "deleted observation"] {
        assert_eq!(
            f.compare(json!({"view":"memory","query":query})).await?["window"]["total"],
            0
        );
    }
    let masked = f.compare(json!({"view":"note","record":"memo-0"})).await?;
    assert_eq!(masked["notes"][0]["text"], "[redacted credential]");
    assert_eq!(
        masked["review_dates"],
        json!({"memo-0":"[redacted credential]"})
    );
    let detail = f.compare(json!({"view":"note","record":"memo-55"})).await?;
    assert_eq!(detail["note_versions"], json!({"memo-55":3}));
    assert_eq!(detail["review_dates"], json!({"memo-55":"2031-02-01"}));
    assert_eq!(
        detail["retention"],
        json!({"memo-55":{"days":7,"until":1770604800}})
    );
    assert!(detail["agents"].as_array().unwrap().len() >= 3);
    for record in ["memo-1", "password=legacy-secret", "absent"] {
        let fields = json!({"view":"note","record":record});
        for d in [&f.full, &f.switching, &open(&f.root).await?] {
            assert_eq!(state(d, fields.clone()).await.unwrap_err(), "unknown note");
        }
    }
    Ok(())
}

#[tokio::test]
async fn settings_keep_controls_and_all_collection_tokens_expire_after_a_write() -> Answer<()> {
    let f = Fixture::new().await?;
    let page = f.compare(json!({"view":"settings"})).await?;
    assert_eq!(page["events"].as_array().unwrap().len(), 1);
    assert_eq!(page["policy"]["restrictions"][0]["id"], "cto");
    assert_eq!(page["connections"]["cto"]["model"], "offline");
    assert_eq!(page["spend"]["roles"]["cpo"]["held"], "30");
    // The released entry is the only evidence for this role in the ledger.
    assert_eq!(page["spend"]["roles"]["cto"]["held"], "0");
    assert_eq!(page["skills"].as_array().unwrap().len(), 1);
    assert_eq!(page["skills"][0]["id"], "brief");
    assert_eq!(page["skills"][0]["text"], "");
    assert_eq!(page["schedules"][0]["id"], "morning");
    assert!(!page.to_string().contains("private task title"));
    assert!(!page.to_string().contains("private goal"));
    let token = &page["window"]["token"];
    f.writer
        .call(request(
            "note-pin",
            json!({"id":"memo-55","version":"3","pinned":"false"}),
        ))
        .await?;
    state(&f.full, json!({"page_size":"100"})).await?;
    for scope in [
        "memory",
        "note",
        "skills",
        "outbox",
        "workflows",
        "settings",
    ] {
        let mut fields = json!({"view":scope,"known":token});
        if scope == "note" {
            fields["record"] = json!("memo-55");
        }
        assert_eq!(
            state(&f.switching, fields.clone()).await.unwrap_err(),
            "stale version"
        );
        fields.as_object_mut().unwrap().remove("known");
        let next = f.compare(fields).await?;
        assert_ne!(&next["window"]["token"], token);
        // A current generation does not authorize access to cached owner data.
        let mut restricted = json!({"view":scope,"known":next["window"]["token"]});
        if scope == "note" {
            restricted["record"] = json!("memo-55");
        }
        assert!(
            f.switching
                .as_member(request("state", restricted), "reviewer")
                .await
                .is_err()
        );
        if scope == "note" {
            assert_eq!(next["notes"][0]["pinned"], false);
            assert_eq!(next["note_versions"]["memo-55"], 4);
        }
    }
    Ok(())
}

#[tokio::test]
async fn editor_choices_keep_only_the_selected_members_work_and_last_run_link() -> Answer<()> {
    let f = Fixture::new().await?;
    let choices = f.compare(json!({"view":"roster","record":"cpo"})).await?;
    assert_eq!(choices["tasks"].as_array().unwrap().len(), 1);
    assert_eq!(choices["tasks"][0]["id"], "DEMO-1");
    assert_eq!(choices["tasks"][0]["criteria"], "");
    assert_eq!(choices["runs"].as_array().unwrap().len(), 1);
    assert_eq!(choices["runs"][0]["id"], "newest");
    assert_eq!(choices["runs"][0]["status"], "cancelled");
    assert_eq!(choices["grants"], json!({}));
    assert!(
        choices["skills"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["id"] == "brief")
    );
    assert!(
        choices["skills"]
            .as_array()
            .unwrap()
            .iter()
            .all(|s| s["reviewed"] == true && s["text"] == "" && s["digest"] == "")
    );
    let reviewer = f
        .compare(json!({"view":"roster","record":"reviewer"}))
        .await?;
    assert_eq!(reviewer["grants"], json!({"reviewer":"reviewer"}));
    let new = f.compare(json!({"view":"roster"})).await?;
    assert_eq!(new["grants"], json!({}));
    assert_eq!(new["tasks"], json!([]));
    let schedule = f.compare(json!({"view":"schedule_options"})).await?;
    assert_eq!(schedule["tasks"].as_array().unwrap().len(), 2);
    assert_eq!(schedule["tasks"][1]["id"], "other");
    assert_eq!(schedule["skills"], json!([]));
    for v in [&choices, &reviewer, &new, &schedule] {
        assert!(!v.to_string().contains("private "));
        assert_eq!(v["notes"], json!([]));
        assert_eq!(v["attempts"], json!([]));
        assert_eq!(v["messages"], json!([]));
    }
    for fields in [
        json!({"view":"roster","record":"missing"}),
        json!({"view":"roster","record":""}),
        json!({"view":"roster","query":"x"}),
        json!({"view":"schedule_options","record":"cpo"}),
        json!({"view":"schedule_options","offset":"1"}),
    ] {
        assert!(state(&f.switching, fields).await.is_err());
    }
    Ok(())
}
