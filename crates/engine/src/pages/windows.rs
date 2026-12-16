use super::*;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

const LIMIT: usize = 50;
const SEARCH: [&str; 9] = [
    "/agents",
    "/tasks",
    "/messages",
    "/runs",
    "/skills",
    "/notes",
    "/schedules",
    "/board/flows",
    "/board/posts",
];

#[derive(Default)]
pub(super) struct Windows {
    order: HashMap<&'static str, Vec<usize>>,
    search: OnceLock<(index::Index, Vec<usize>)>,
    related: HashMap<String, Vec<usize>>,
    overview: Vec<usize>,
    open: usize,
    blocked: HashSet<usize>,
    failures: HashSet<usize>,
}

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or_default()
}
impl Windows {
    fn build(rows: &[Row]) -> Self {
        let mut this = Self::default();
        let mut done = HashSet::new();
        let mut last = HashMap::new();
        for (i, row) in rows.iter().enumerate() {
            let v = &row.value;
            match row.path {
                "/tasks" if v["status"] == "done" => {
                    done.insert(text(v, "id"));
                }
                "/runs" => {
                    last.insert(text(v, "task"), i);
                }
                _ => {}
            }
        }
        for (i, row) in rows.iter().enumerate() {
            let v = &row.value;
            if SEARCH.contains(&row.path) && !(row.path == "/notes" && v["status"] == "deleted") {
                this.order.entry(row.path).or_default().push(i);
            }
            let include = match row.path {
                "/tasks" if v["status"] != "done" => {
                    this.open += 1;
                    let blocked = text(v, "dependencies")
                        .split(',')
                        .map(str::trim)
                        .any(|dep| !dep.is_empty() && !done.contains(dep));
                    if blocked {
                        this.blocked.insert(i);
                    }
                    this.open <= 6 || blocked
                }
                "/runs" => {
                    let task = text(v, "task");
                    let failed = v["status"] == "failed"
                        && !done.contains(task)
                        && last.get(task) == Some(&i);
                    if failed {
                        this.failures.insert(i);
                    }
                    failed || v["decision"] == "pending" || v["status"] == "manual"
                }
                "/agents" | "/schedules" => true,
                "/messages" => v["ack"] == false,
                "/board/posts" => v["status"] == "pending",
                "/board/flows" => {
                    v["status"] == "active"
                        && v["steps"].as_array().is_some_and(|steps| {
                            steps
                                .iter()
                                .any(|s| s["gate"] == true && s["status"] == "ready")
                        })
                }
                "/attempts" | "/transmissions" | "/snapshotPins" | "/reviewedSkills"
                | "/note_versions" | "/retention" | "/review_dates" => {
                    let key = row.key.as_deref().unwrap_or_else(|| text(v, "run"));
                    this.related.entry(key.to_string()).or_default().push(i);
                    false
                }
                _ => false,
            };
            if include {
                this.overview.push(i);
            }
        }
        for (k, ids) in &mut this.order {
            match *k {
                "/runs" | "/skills" => ids.reverse(),
                "/notes" => ids.sort_by_key(|i| rows[*i].value["pinned"] != true),
                "/messages" => ids.sort_by_key(|i| rows[*i].value["ack"] == true),
                _ => {}
            }
        }
        this
    }

    fn hits(&self, rows: &[Row], query: &str) -> Vec<usize> {
        let (index, order) = self.search.get_or_init(|| {
            let mut index = index::Index::default();
            let mut order = vec![];
            for path in SEARCH {
                for &id in self.order.get(path).into_iter().flatten() {
                    index.insert(order.len(), &rows[id].value);
                    order.push(id);
                }
            }
            (index, order)
        });
        index
            .matches(query)
            .into_iter()
            .map(|pos| order[pos])
            .collect()
    }
    fn select(
        &self,
        rows: &[Row],
        scope: &str,
        query: &str,
        offset: usize,
    ) -> Answer<(Vec<usize>, usize, usize)> {
        let paths: &[&str] = match scope {
            "work" => &["/tasks"],
            "activity" => &["/runs"],
            "memory" => &["/notes"],
            "search" => &SEARCH,
            _ => return Err("invalid view".into()),
        };
        let page = |total: usize| {
            if offset >= total {
                total.saturating_sub(1) / LIMIT * LIMIT
            } else {
                offset
            }
        };
        if !query.is_empty() {
            // Index positions in display order. A rare hit only visits the
            // candidate postings, even when the match is on the last page.
            let hits: Vec<_> = self
                .hits(rows, query)
                .into_iter()
                .filter(|&id| paths.contains(&rows[id].path))
                .collect();
            let start = page(hits.len());
            return Ok((
                hits[start..(start + LIMIT).min(hits.len())].to_vec(),
                start,
                hits.len(),
            ));
        }
        let groups = paths.iter().filter_map(|path| self.order.get(path));
        let total = groups.clone().map(Vec::len).sum();
        let start = page(total);
        let mut skip = start;
        let mut selected = vec![];
        for ids in groups {
            selected.extend(ids.iter().skip(skip).take(LIMIT - selected.len()).copied());
            skip = skip.saturating_sub(ids.len());
            if selected.len() == LIMIT {
                break;
            }
        }
        Ok((selected, start, total))
    }
}

impl Projection {
    pub(super) fn window(&self, args: &Args, known: bool) -> Answer {
        let scope = required(args, "view")?;
        let overview = scope == "overview";
        let detail = matches!(scope, "task" | "note" | "run");
        let collection = matches!(scope, "skills" | "outbox" | "workflows" | "inbox");
        let unchanged = overview && known && !args.contains_key("part");
        let query = get(args, "query");
        if query.len() > 1024
            || (overview || detail) && args.contains_key("query")
            || (overview || detail || collection) && args.contains_key("offset")
            || detail != args.contains_key("record")
        {
            return Err("invalid view fields".into());
        }
        let offset = args
            .get("offset")
            .map(|n| n.parse::<u32>())
            .transpose()
            .map_err(|_| "invalid offset")?
            .unwrap_or(0) as usize;
        let windows = self.windows.get_or_init(|| Windows::build(&self.rows));
        let mut data = self.header.clone();
        let (mut ids, start, total) = if overview {
            (
                if unchanged {
                    vec![]
                } else {
                    windows.overview.clone()
                },
                0,
                windows.overview.len(),
            )
        } else if collection {
            let matched = (!query.is_empty()).then(|| {
                windows
                    .hits(&self.rows, query)
                    .into_iter()
                    .collect::<HashSet<_>>()
            });
            let ids: Vec<_> = self
                .rows
                .iter()
                .enumerate()
                .filter_map(|(i, r)| {
                    let include = match scope {
                        "skills" => r.path == "/skills",
                        "outbox" => r.path == "/board/posts",
                        "workflows" => r.path == "/board/flows",
                        _ => {
                            r.path == "/messages"
                                || (matches!(r.path, "/runs" | "/board/posts" | "/board/flows")
                                    && windows.overview.binary_search(&i).is_ok())
                        }
                    };
                    (include && matched.as_ref().is_none_or(|m| m.contains(&i))).then_some(i)
                })
                .collect();
            let total = ids.len();
            (ids, 0, total)
        } else if scope == "run" {
            let id = required(args, "record")?;
            let run = windows
                .order
                .get("/runs")
                .into_iter()
                .flatten()
                .copied()
                .find(|&i| self.rows[i].value["id"] == id)
                .ok_or("unknown run")?;
            let agent = text(&self.rows[run].value, "agent");
            let skill = self
                .rows
                .iter()
                .find(|r| r.path == "/skillBindings" && r.key.as_deref() == Some(id))
                .and_then(|r| r.value.as_str());
            let mut ids = vec![run];
            for (i, row) in self.rows.iter().enumerate() {
                if match row.path {
                    "/attempts" => row.value["run"] == id,
                    "/connections" | "/spend/roles" => row.key.as_deref() == Some(agent),
                    "/skillBindings" | "/transmissions" => row.key.as_deref() == Some(id),
                    "/skills" => {
                        skill.is_some_and(|s| row.value["id"] == s && row.value["reviewed"] == true)
                    }
                    _ => false,
                } {
                    ids.push(i);
                }
            }
            (ids, 0, 1)
        } else if detail {
            let record = required(args, "record")?;
            let path = if scope == "task" { "/tasks" } else { "/notes" };
            if !windows
                .order
                .get(path)
                .into_iter()
                .flatten()
                .any(|&i| self.rows[i].value["id"] == record)
            {
                return Err(if scope == "task" {
                    "unknown task"
                } else {
                    "unknown note"
                }
                .into());
            }
            let mut ids = Vec::new();
            for (i, row) in self.rows.iter().enumerate() {
                if match row.path {
                    "/agents" => true,
                    "/runs" => scope == "task" && row.value["task"] == record,
                    "/tasks" => scope == "task" && row.value["id"] == record,
                    "/notes" => scope == "note" && row.value["id"] == record,
                    "/note_versions" | "/review_dates" | "/retention" => {
                        scope == "note" && row.key.as_deref() == Some(record)
                    }
                    _ => false,
                } {
                    ids.push(i);
                }
            }
            (ids, 0, 1)
        } else {
            windows.select(&self.rows, scope, query, offset)?
        };
        if !overview && !detail {
            let mut links = std::collections::BTreeSet::new();
            for &i in &ids {
                let row = &self.rows[i];
                let key = text(&row.value, "id");
                for &linked in windows.related.get(key).into_iter().flatten() {
                    let r = &self.rows[linked];
                    if match (row.path, r.path) {
                        ("/runs", "/attempts") => r.value["number"] == row.value["attempt"],
                        ("/skills", "/snapshotPins" | "/reviewedSkills")
                        | ("/runs", "/transmissions") => true,
                        _ => false,
                    } {
                        links.insert(linked);
                    }
                }
            }
            ids.extend(links);
        }
        // A visible row can contain a large draft or history. Keep one
        // logical window atomic while bounding each transport response.
        let key = || {
            digest(json!([self.generation, scope, offset, query, get(args, "record")]).to_string())
        };
        let first = if let Some(part) = args.get("part") {
            let (prefix, n) = part.split_once('.').ok_or("invalid part")?;
            if prefix != key() {
                return Err("invalid part".into());
            }
            n.parse::<usize>()
                .ok()
                .filter(|n| *n > 0 && *n < ids.len())
                .ok_or("invalid part")?
        } else {
            0
        };
        let mut bytes = 0;
        let mut end = first;
        let mut blocked = Vec::new();
        let mut failures = Vec::new();
        for &id in &ids[first..] {
            let row = &self.rows[id];
            let flag = if overview && windows.blocked.contains(&id) {
                Some(&mut blocked)
            } else if overview && windows.failures.contains(&id) {
                Some(&mut failures)
            } else {
                None
            };
            bytes += row.cost;
            if flag.is_some() {
                bytes += serde_json::to_vec(&row.value["id"]).map_err(err)?.len() + 1;
            }
            if bytes > 8 * 1024 * 1024 {
                if end == first {
                    return Err("request too large".into());
                }
                break;
            }
            if let Some(items) = flag {
                items.push(&row.value["id"]);
            }
            end += 1;
        }
        Self::append(&mut data, ids[first..end].iter().map(|&i| &self.rows[i]))?;
        data["window"] = json!({"scope":scope,"token":self.generation,"total":total,"offset":start,
            "open_tasks":windows.open,"unchanged":unchanged,"blocked":blocked,"failures":failures});
        if end < ids.len() {
            data["window"]["more"] = json!(format!("{}.{}", key(), end));
        }
        Ok(data)
    }
}
