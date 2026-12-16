use contracts::Request;
use engine::{Answer, Desk};
use serde_json::{Value, json};

async fn call(d: &Desk, name: &str, a: Value) -> Answer {
    d.call(Request {
        workspace: "sample".into(),
        action: name.into(),
        args: serde_json::from_value(a).unwrap(),
    })
    .await
}

#[tokio::test]
async fn operator_assessment_is_immutable_and_bound_to_the_run_base_and_revision() -> Answer<()> {
    let root = tempfile::tempdir().unwrap();
    let d = Desk::at(root.path().to_owned(), || 100).await?;
    call(&d, "init", json!({"template":"demo"})).await?;
    let run = call(
        &d,
        "start",
        json!({"task":"DEMO-1","agent":"cpo","runtime":"demo","key":"r"}),
    )
    .await?;
    d.tick("sample").await?;
    let state = call(&d, "state", json!({})).await?;
    let base = &state["skills"][0]["digest"];
    let mut proposals = vec![];
    for (i, verdict) in ["fail", "pass", "pass"].iter().enumerate() {
        let text = format!(
            "---\nname: evidence\ndescription: Check evidence\n---\nCite the source. Revision {i}."
        );
        let mut a = json!({"id":"brief","run":run["id"],"base":base,"input":"Report A lists five items.","expected":"Cite the source.","text":text,"outcome":"Give the count and identify the report."});
        let mut bad = a.clone();
        bad["outcome"] = json!("api_key=fixture-secret");
        assert!(call(&d, "skill", bad).await.is_err());
        call(&d, "skill", a.clone()).await?;
        let current = call(&d, "state", json!({})).await?;
        let hash = &current["skillChecks"][i]["digest"];
        let mut approval = json!({"id":"brief","digest":hash});
        assert!(call(&d, "review-skill", approval.clone()).await.is_err());
        a.as_object_mut().unwrap().remove("text");
        a.as_object_mut().unwrap().remove("expected");
        a["digest"] = hash.clone();
        a["verdict"] = json!(verdict);
        a["output"] = json!(if i == 0 {
            "Five."
        } else {
            "There are five items in report A."
        });
        a["reason"] = json!(if i == 0 {
            "Missing attribution."
        } else {
            "Count and report are identified."
        });
        for field in [
            "run", "base", "input", "outcome", "digest", "verdict", "output", "reason",
        ] {
            let mut bad = a.clone();
            bad[field] = json!("api_key=fixture-secret");
            assert!(call(&d, "evaluate-skill", bad).await.is_err());
        }
        call(&d, "evaluate-skill", a.clone()).await?;
        a["verdict"] = json!("pass");
        assert!(call(&d, "evaluate-skill", a).await.is_err());
        let current = call(&d, "state", json!({})).await?;
        let evidence = &current["skillChecks"][i]["evaluation"];
        assert_eq!(evidence["passed"], i != 0);
        approval["evaluation"] = evidence["fingerprint"].clone();
        proposals.push(approval);
    }
    drop(d);
    let d = Desk::at(root.path().to_owned(), || 101).await?;
    let mut stale = proposals[1].clone();
    stale["evaluation"] = proposals[2]["evaluation"].clone();
    assert!(call(&d, "review-skill", stale).await.is_err());
    assert!(
        call(&d, "review-skill", proposals[0].clone())
            .await
            .is_err()
    );
    call(&d, "review-skill", proposals[1].clone()).await?;
    assert!(
        call(&d, "review-skill", proposals[2].clone())
            .await
            .is_err()
    );
    Ok(())
}
