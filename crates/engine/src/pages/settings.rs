//! Settings needs IDs for policy scopes, connection and spending controls, and
//! selectable Git and MCP tasks. It never needs a run body or skill instructions.
use super::Row;
use serde_json::Value;
use std::collections::HashSet;

pub(super) fn select(rows: &[Row]) -> Vec<usize> {
    let mut skills = HashSet::new();
    rows.iter()
        .enumerate()
        .filter_map(|(index, row)| {
            let include = match row.path {
                "/agents"
                | "/tasks"
                | "/connections"
                | "/localGrants"
                | "/policy/restrictions"
                | "/spend/roles"
                | "/engineering/tickets" => true,
                // Policy restrictions bind to an ID, not to an individual revision.
                "/skills" => row.value["id"].as_str().is_some_and(|id| skills.insert(id)),
                "/schedules" => {
                    row.value["enabled"] == true
                        && row.value["task"]
                            .as_str()
                            .is_some_and(|id| !id.trim().is_empty())
                }
                "/toolReceipts" => row.value["tool"] == "echo",
                _ => false,
            };
            include.then_some(index)
        })
        .collect()
}

fn keep_strings(value: &mut Value, fields: &[&str]) {
    if let Some(record) = value.as_object_mut() {
        for (name, field) in record {
            if field.is_string() && !fields.contains(&name.as_str()) {
                *field = Value::String(String::new());
            }
        }
    }
}

pub(super) fn trim(data: &mut Value, rows: &[Row]) {
    // Work on the copied response only. A task's claimant or ticket may be on
    // another transport part, so eligibility is resolved against the projection.
    if let Some(tasks) = data["tasks"]
        .as_array_mut()
        .filter(|tasks| !tasks.is_empty())
    {
        let mut active = HashSet::new();
        let mut tickets = HashSet::new();
        for row in rows {
            match row.path {
                "/agents" if row.value["status"] == "active" => {
                    if let Some(id) = row.value["id"].as_str() {
                        active.insert(id);
                    }
                }
                "/engineering/tickets" => {
                    if let Some(id) = row.value["task"].as_str() {
                        tickets.insert(id);
                    }
                }
                _ => {}
            }
        }
        for task in tasks {
            let claimed = task["status"] == "claimed"
                && task["owner"].as_str().is_some_and(|id| active.contains(id));
            let ticket = task["id"].as_str().is_some_and(|id| tickets.contains(id));
            if claimed || ticket {
                keep_strings(task, &["id", "status", "owner", "title", "criteria"]);
            } else {
                keep_strings(task, &["id", "status"]);
            }
        }
    }
    if let Some(agents) = data["agents"].as_array_mut() {
        for agent in agents {
            keep_strings(agent, &["id", "name", "kind", "status", "runtime"]);
        }
    }
    if let Some(skills) = data["skills"].as_array_mut() {
        for skill in skills {
            keep_strings(skill, &["id"]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Answer, Desk};
    use contracts::Request;
    use serde_json::json;

    fn row(path: &'static str, value: Value) -> Row {
        Row {
            path,
            value,
            key: None,
            cost: 1,
        }
    }

    #[test]
    fn settings_selects_only_controls_and_one_row_per_skill() {
        let rows = [
            row("/skills", json!({"id":"draft","text":"old"})),
            row("/skills", json!({"id":"draft","text":"new"})),
            row("/skills", json!({"id":"review"})),
            row("/schedules", json!({"enabled":true,"task":"job"})),
            row("/schedules", json!({"enabled":false,"task":"job"})),
            row("/schedules", json!({"enabled":true,"task":""})),
            row("/toolReceipts", json!({"tool":"echo"})),
            row("/toolReceipts", json!({"tool":"different"})),
        ];
        assert_eq!(select(&rows), vec![0, 2, 3, 6]);
        let selected = [
            "/agents",
            "/tasks",
            "/connections",
            "/localGrants",
            "/policy/restrictions",
            "/spend/roles",
            "/engineering/tickets",
        ];
        for path in super::super::COLLECTIONS {
            if matches!(*path, "/schedules" | "/skills" | "/toolReceipts") {
                continue;
            }
            assert_eq!(
                select(&[row(path, json!({}))]).len(),
                usize::from(selected.contains(path)),
                "{path}"
            );
        }
    }

    #[test]
    fn settings_keeps_ticket_context_across_parts_without_changing_originals() {
        let rows = [
            row("/agents", json!({"id":"owner","status":"active"})),
            row("/agents", json!({"id":"former","status":"archived"})),
            row("/engineering/tickets", json!({"task":"finished"})),
        ];
        let task = |id: &str, owner: &str, status: &str| {
            json!({
                "id":id,"owner":owner,"status":status,"title":"Title","criteria":"Check",
                "branch":"private","link":"private","dependencies":"private","collaborators":"private"
            })
        };
        let original = json!({
            "tasks":[
                task("working","owner","claimed"),
                task("finished","former","done"),
                task("paused","former","claimed"),
                task("other","owner","open")
            ],
            "skills":[{"id":"draft","path":"private","text":"private","description":"private"}],
            "agents":[{"id":"owner","name":"Admin","goal":"private","department":"private","kind":"human","runtime":"manual"}]
        });
        let mut part = original.clone();
        trim(&mut part, &rows);
        assert!(!part.to_string().contains("private"));
        assert_eq!(part["agents"][0]["name"], "Admin");
        assert_eq!(part["skills"][0]["id"], "draft");
        for index in 0..4 {
            assert_eq!(part["tasks"][index]["id"], original["tasks"][index]["id"]);
            assert_eq!(
                part["tasks"][index]["criteria"],
                if index < 2 { "Check" } else { "" }
            );
            assert_eq!(
                part["tasks"][index]["title"],
                if index < 2 { "Title" } else { "" }
            );
        }
    }

    #[tokio::test]
    async fn settings_window_round_trips_and_rejects_stale_generations() -> Answer<()> {
        let tmp = tempfile::tempdir().unwrap();
        let desk = Desk::at(tmp.path().to_owned(), || 1770000000).await?;
        let request = |action: &str, fields: Value| Request {
            workspace: "sample".into(),
            action: action.into(),
            args: serde_json::from_value(fields).unwrap(),
        };
        desk.call(request("init", json!({"template":"demo"})))
            .await?;
        let full = desk
            .call(request("state", json!({"view":"overview"})))
            .await?;
        let token = &full["window"]["token"];
        let args = json!({"view":"settings","known":token});
        let page = desk.call(request("state", args.clone())).await?;
        assert_eq!(page["window"]["scope"], "settings");
        assert_eq!(page["window"]["token"], *token);
        assert_eq!(page["policy"], full["policy"]);
        assert_eq!(page["events"].as_array().unwrap().len(), 1);
        assert_eq!(page["skills"][0]["id"], "brief");
        assert_eq!(page["skills"][0]["text"], "");
        assert_eq!(page["manifests"], json!({}));
        for field in ["notes", "runs", "messages", "attempts", "skillChecks"] {
            assert_eq!(page[field], json!([]));
        }
        for field in ["query", "record", "offset"] {
            let mut invalid = args.clone();
            invalid[field] = json!("0");
            assert!(desk.call(request("state", invalid)).await.is_err());
        }
        desk.call(request("budget", json!({"limit":"123"}))).await?;
        assert!(desk.call(request("state", args)).await.is_err());
        let original = desk
            .call(request("state", json!({"view":"skills"})))
            .await?;
        assert_ne!(original["skills"][0]["text"], "");
        Ok(())
    }
}
