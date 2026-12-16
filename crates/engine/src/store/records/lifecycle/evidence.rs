//! Collect references only. The planning domain validates the graph,
//! pins its inputs and checks the current actor, task and approval.
use super::*;

#[derive(Default)]
pub(super) struct References {
    pub tasks: BTreeSet<String>,
    pub runs: BTreeSet<String>,
}
impl References {
    fn include(&mut self, steps: &Value) {
        for step in steps.as_array().into_iter().flatten() {
            for (key, ids) in [("run", &mut self.runs), ("task", &mut self.tasks)] {
                if let Some(id) = step[key].as_str().filter(|v| !v.is_empty()) {
                    ids.insert(id.into());
                }
            }
        }
    }
}

pub(super) async fn load(
    db: &mut SqliteConnection,
    w: &str,
    root: &mut Value,
    mode: RunRead<'_>,
) -> Answer<References> {
    let mut refs = References::default();
    let flows = root["board"]["flows"].as_array_mut().ok_or(INVALID)?;
    // The board is bounded and creation uses the absolute workflow count.
    // Terminal graphs retain their evidence without rereading the archive.
    let rows: Vec<String> = sqlx::query_scalar(
        "SELECT payload FROM workspace_records WHERE slug=? AND kind='flows' ORDER BY position",
    )
    .bind(w)
    .fetch_all(db)
    .await
    .map_err(err)?;
    for row in rows {
        let flow: Value = serde_json::from_str(&row).map_err(err)?;
        if flow["status"] == "active" {
            refs.include(&flow["steps"]);
        }
        flows.push(flow);
    }
    if let RunRead::Flow(args) = mode
        && let Some(raw) = args.get("steps")
        && let Ok(steps) = serde_json::from_str(raw)
    {
        refs.include(&steps);
    }
    Ok(refs)
}
