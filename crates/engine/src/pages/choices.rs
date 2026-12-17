//! The same small editor records must be produced from the complete cache,
//! inline storage and normalized SQL, including their transport byte costs.
use super::*;

pub(super) fn select(rows: &[Row], args: &Args) -> Answer<Vec<usize>> {
    let roster = get(args, "view") == "roster";
    let member = args.get("record").map(String::as_str);
    if member.is_some_and(|id| {
        id.trim().is_empty() || !rows.iter().any(|r| r.path == "/agents" && r.id() == id)
    }) {
        return Err("unknown agent".into());
    }
    let mut ids = Vec::new();
    let mut have_run = false;
    for (i, row) in rows.iter().enumerate().rev() {
        let include = match row.path {
            "/agents" => true,
            "/tasks" if !roster => true,
            "/skills" => roster && row.json()["reviewed"] == true,
            "/grants" => member.is_some() && row.key.as_deref() == member,
            "/tasks" => {
                member.is_some_and(|id| matches!(&row.payload,Payload::Task(t) if t.owner == id))
            }
            "/runs" if !have_run && member.is_some() => {
                have_run = row.json()["agent"].as_str() == member;
                have_run
            }
            _ => false,
        };
        if include {
            ids.push(i)
        }
    }
    ids.reverse();
    Ok(ids)
}

pub(super) fn reduce(row: &Row, roster: bool) -> Answer<Row> {
    let mut item = row.json().into_owned();
    let fields: &[&str] = match row.path {
        "/agents" => &["id", "kind"],
        "/tasks" if roster => &["id", "title", "owner"],
        "/tasks" | "/skills" => &["id"],
        "/runs" => &["id", "agent", "status"],
        "/grants" => return Row::new(row.path, row.key.clone(), item),
        _ => return Err("invalid editor record".into()),
    };
    for (k, v) in item.as_object_mut().ok_or("invalid editor record")? {
        if !fields.contains(&k.as_str()) {
            if v.is_string() {
                *v = json!("");
            }
            if v.is_number() {
                *v = json!(0);
            }
        }
    }
    Row::new(row.path, None, item)
}
