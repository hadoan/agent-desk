use super::*;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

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
    // Postings use projection row IDs. Keep display rank separate so an
    // acknowledgement never shifts every following message's postings.
    search: OnceLock<(index::Index, Vec<usize>)>,
    related: HashMap<String, Vec<usize>>,
    overview: Vec<usize>,
    unread: usize,
    unread_ids: Option<Vec<String>>,
    open: usize,
    blocked: HashSet<usize>,
    failures: HashSet<usize>,
    selected_page: Option<(usize, usize)>,
}

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or_default()
}
impl Windows {
    pub(super) fn open_tasks(&self) -> usize {
        self.open
    }

    fn ranks(order: &HashMap<&'static str, Vec<usize>>, len: usize) -> Vec<usize> {
        let mut ranks = vec![usize::MAX; len];
        for (rank, &id) in SEARCH
            .iter()
            .filter_map(|path| order.get(path))
            .flatten()
            .enumerate()
        {
            ranks[id] = rank;
        }
        ranks
    }

    pub(super) fn messages_changed(&mut self, rows: &[Row], changed: &[usize]) {
        // The only allowed transition is unread to acknowledged. Storage
        // IDs remain stable. Merge newly acknowledged rows into the tail.
        let Some(ids) = self.order.get_mut("/messages") else {
            return;
        };
        let first = self.search.get().map(|(_, ranks)| ranks[ids[0]]);
        let moved = if let [id] = changed
            && let Ok(from) = ids[..self.unread].binary_search(id)
        {
            // Both partitions are already ordered by storage position. Only
            // the span from the old rank to the new rank needs to move.
            let end = self.unread + ids[self.unread..].partition_point(|other| other < id);
            ids[from..end].rotate_left(1);
            self.unread -= 1;
            from..end
        } else {
            ids.sort_unstable_by_key(|&id| (rows[id].acknowledged(), id));
            self.unread = ids.partition_point(|&id| !rows[id].acknowledged());
            0..ids.len()
        };
        self.overview.retain(|i| changed.binary_search(i).is_err());
        if let (Some((index, ranks)), Some(first)) = (self.search.get_mut(), first) {
            for offset in moved {
                ranks[ids[offset]] = first + offset;
            }
            for &id in changed {
                index.insert_row(id, &rows[id]);
            }
        }
    }

    // A group grew inside the projection. Refresh row references including
    // links and dashboard membership, preserving the existing text index.
    // Only the changed and newly appended rows need scalar extraction.
    pub(super) fn rows_inserted(
        &mut self,
        rows: &[Row],
        at: usize,
        count: usize,
        changed: &[usize],
    ) {
        let search = self.search.take();
        *self = Self::build(rows);
        if let Some((mut index, _)) = search {
            index.make_room(at, count);
            for &id in changed {
                index.insert_row(id, &rows[id]);
            }
            self.search = OnceLock::from((index, Self::ranks(&self.order, rows.len())));
        }
    }

    pub(super) fn tasks_changed(
        &mut self,
        rows: &[Row],
        old_count: usize,
        changed: &[usize],
        refresh_summary: bool,
    ) {
        if refresh_summary {
            // A completion can unblock tasks even without an append.
            let count = rows.partition_point(|r| r.path == "/tasks");
            self.rows_inserted(rows, old_count, count - old_count, changed);
        } else {
            self.reindex(rows, changed);
        }
    }

    pub(super) fn reindex(&mut self, rows: &[Row], changed: &[usize]) {
        if let Some((index, _)) = self.search.get_mut() {
            for &position in changed {
                index.insert_row(position, &rows[position]);
            }
        }
    }

    fn build(rows: &[Row]) -> Self {
        Self::with_summary(rows, None)
    }

    fn with_summary(rows: &[Row], summary: Option<&crate::store::WindowSummary>) -> Self {
        let mut done: HashSet<&str> = summary
            .into_iter()
            .flat_map(|s| s.done.iter().map(String::as_str))
            .collect();
        let mut this = Self::default();
        let mut last = HashMap::new();
        for (i, row) in rows.iter().enumerate() {
            match &row.payload {
                Payload::Task(t) if t.status == "done" => {
                    done.insert(t.id.as_str());
                }
                Payload::Json(v) if row.path == "/runs" => {
                    last.insert(text(v, "task"), i);
                }
                _ => {}
            }
        }
        for (i, row) in rows.iter().enumerate() {
            if SEARCH.contains(&row.path)
                && !(row.path == "/notes" && row.json()["status"] == "deleted")
            {
                this.order.entry(row.path).or_default().push(i);
            }
            let v = match &row.payload {
                Payload::Task(t) => {
                    if t.status == "done" {
                        continue;
                    }
                    this.open += 1;
                    let blocked = blocked(&t.dependencies, &done);
                    if blocked {
                        this.blocked.insert(i);
                    }
                    if this.open <= OVERVIEW_TASKS || blocked {
                        this.overview.push(i);
                    }
                    continue;
                }
                // Scoped search never supplies a dashboard. Its message group
                // still tracks unread membership for incremental reordering.
                Payload::Run(_) => continue,
                Payload::Message(m) => {
                    this.unread += usize::from(!m.ack);
                    continue;
                }
                Payload::Json(v) => v,
            };
            let include = match row.path {
                "/runs" => {
                    let task = text(v, "task");
                    let failed = v["status"] == "failed"
                        && !done.contains(task)
                        && last.get(task) == Some(&i)
                        // A pending failure can be followed by a hidden success.
                        && summary.is_none_or(|s| s.failed_tasks.contains(task));
                    if failed {
                        this.failures.insert(i);
                    }
                    failed || v["decision"] == "pending" || v["status"] == "manual"
                }
                "/agents" | "/schedules" => true,
                "/messages" => {
                    let unread = v["ack"] == false;
                    this.unread += usize::from(unread);
                    unread
                }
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
                "/notes" => ids.sort_by_key(|i| rows[*i].json()["pinned"] != true),
                "/messages" => ids.sort_by_key(|i| rows[*i].acknowledged()),
                _ => {}
            }
        }
        this
    }

    fn hits(&self, rows: &[Row], query: &str) -> Vec<usize> {
        let (index, ranks) = self.search.get_or_init(|| {
            let mut index = index::Index::default();
            for path in SEARCH {
                for &id in self.order.get(path).into_iter().flatten() {
                    index.insert_row(id, &rows[id]);
                }
            }
            (index, Self::ranks(&self.order, rows.len()))
        });
        let mut hits = index.matches(query);
        hits.sort_unstable_by_key(|&id| ranks[id]);
        hits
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
            "handoffs" => &["/messages"],
            "memory" => &["/notes"],
            "search" => &SEARCH,
            _ => return Err("invalid view".into()),
        };
        if let Some((start, total)) = self.selected_page {
            // The cache key includes the collection, offset and generation.
            // Storage already sliced these rows. Apply only the display order.
            return Ok((
                self.order.get(paths[0]).cloned().unwrap_or_default(),
                start,
                total,
            ));
        }
        if !query.is_empty() {
            // Index positions in display order. A rare hit only visits the
            // candidate postings, even when the match is on the last page.
            let hits: Vec<_> = self
                .hits(rows, query)
                .into_iter()
                .filter(|&id| paths.contains(&rows[id].path))
                .collect();
            let start = page_start(offset, hits.len());
            return Ok((
                hits[start..(start + LIMIT).min(hits.len())].to_vec(),
                start,
                hits.len(),
            ));
        }
        let groups = paths.iter().filter_map(|path| self.order.get(path));
        let total = groups.clone().map(Vec::len).sum();
        let start = page_start(offset, total);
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

// Primary and linked rows have separate sort orders. On a cold search the
// requested run links are resolved between selection and transport slicing.
pub(super) struct WindowPlan {
    ids: Vec<usize>,
    primary: usize,
    start: usize,
    total: usize,
    offset: usize,
    unchanged: bool,
}

impl Projection {
    pub(super) fn initialize_window(&self, summary: crate::store::WindowSummary) {
        self.windows.get_or_init(|| {
            let mut view = Windows::with_summary(&self.rows, Some(&summary));
            if matches!(self.selection, Some(Selection::Dashboard { .. })) {
                view.unread = summary.unread;
                view.unread_ids = summary.unread_ids;
            }
            view.open = summary.open;
            view.selected_page = summary.selected_page;
            view
        });
    }

    pub(super) fn window(&self, args: &Args, known: bool) -> Answer {
        let plan = self.plan(args, known)?;
        self.render(args, plan, &[])
    }

    pub(super) fn plan(&self, args: &Args, known: bool) -> Answer<WindowPlan> {
        let scope = required(args, "view")?;
        let overview = is_overview(scope);
        let settings = scope == "settings";
        let options = matches!(scope, "roster" | "schedule_options");
        let detail = matches!(scope, "task" | "note" | "run");
        let collection = matches!(scope, "skills" | "outbox" | "workflows" | "inbox");
        let unchanged = overview && known && !args.contains_key("part");
        let query = get(args, "query");
        if query.len() > 1024
            || (overview || detail || settings || options) && args.contains_key("query")
            || (overview || detail || collection || settings || options)
                && args.contains_key("offset")
            || (scope != "roster" && detail != args.contains_key("record"))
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
        let (mut ids, start, total) = if overview {
            // Full projections (including inline workspaces) must match
            // the one-preview SQLite projection, even on unchanged polls.
            let mut ids = if unchanged {
                vec![]
            } else {
                windows.overview.clone()
            };
            let mut total = windows.overview.len();
            if scope != "overview" && !matches!(self.selection, Some(Selection::Dashboard { .. })) {
                total -= windows.unread.saturating_sub(1);
                let mut preview = false;
                ids.retain(|&i| {
                    self.rows[i].path != "/messages" || !std::mem::replace(&mut preview, true)
                });
            }
            (ids, 0, total)
        } else if options {
            let ids = super::choices::select(&self.rows, args)?;
            let total = ids.len();
            (ids, 0, total)
        } else if settings {
            let ids = super::settings::select(&self.rows);
            let total = ids.len();
            (ids, 0, total)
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
                .find(|&i| self.rows[i].id() == id)
                .ok_or("unknown run")?;
            let run_value = self.rows[run].json();
            let agent = text(&run_value, "agent");
            let skill = self
                .rows
                .iter()
                .find(|r| r.path == "/skillBindings" && r.key.as_deref() == Some(id))
                .and_then(|r| r.json().as_str().map(str::to_owned));
            let mut ids = vec![run];
            for (i, row) in self.rows.iter().enumerate() {
                if match row.path {
                    "/attempts" => row.json()["run"] == id,
                    "/connections" | "/spend/roles" => row.key.as_deref() == Some(agent),
                    "/skillBindings" | "/transmissions" => row.key.as_deref() == Some(id),
                    "/skills" => {
                        (skill.as_deref() == Some(row.id())
                            || run_value["skill_pins"].get(row.id()).is_some())
                            && row.json()["reviewed"] == true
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
                .any(|&i| self.rows[i].id() == record)
            {
                return Err(if scope == "task" {
                    "unknown task"
                } else {
                    "unknown note"
                }
                .into());
            }
            let mut ids = Vec::new();
            let mut remaining = crate::domain::MAX_HANDOFFS;
            // Keep the latest custody records even in oversized legacy histories.
            for (i, row) in self.rows.iter().enumerate().rev() {
                if match row.path {
                    "/agents" => true,
                    "/runs" | "/messages" if scope == "task" => match &row.payload {
                        Payload::Run(run) => run.task == record,
                        Payload::Message(msg) => remaining > 0 && msg.task == record,
                        Payload::Json(v) => {
                            (row.path != "/messages" || remaining > 0) && v["task"] == record
                        }
                        _ => false,
                    },
                    "/tasks" => scope == "task" && row.id() == record,
                    "/notes" => scope == "note" && row.id() == record,
                    "/note_versions" | "/review_dates" | "/retention" => {
                        scope == "note" && row.key.as_deref() == Some(record)
                    }
                    _ => false,
                } {
                    if row.path == "/messages" {
                        remaining -= 1;
                    }
                    ids.push(i);
                }
            }
            ids.reverse();
            (ids, 0, 1)
        } else {
            windows.select(&self.rows, scope, query, offset)?
        };
        let primary = ids.len();
        if !overview && !detail && !settings && !options {
            let mut links = std::collections::BTreeSet::new();
            for &i in &ids {
                let row = &self.rows[i];
                let key = row.id();
                for &linked in windows.related.get(key).into_iter().flatten() {
                    let r = &self.rows[linked];
                    if match (row.path, r.path) {
                        ("/runs", "/attempts") => r.json()["number"] == row.json()["attempt"],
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
        Ok(WindowPlan {
            ids,
            primary,
            start,
            total,
            offset,
            unchanged,
        })
    }

    pub(super) fn run_keys(&self, plan: &WindowPlan) -> Answer<Vec<(String, u32)>> {
        plan.ids[..plan.primary]
            .iter()
            .map(|&i| &self.rows[i])
            .filter(|r| r.path == "/runs")
            .map(|r| {
                if let Payload::Run(run) = &r.payload {
                    return Ok((run.id.clone(), run.attempt));
                }
                let attempt = r.json()["attempt"]
                    .as_u64()
                    .and_then(|n| u32::try_from(n).ok())
                    .ok_or("invalid attempt")?;
                Ok((r.id().to_owned(), attempt))
            })
            .collect()
    }

    pub(super) fn render(&self, args: &Args, plan: WindowPlan, evidence: &[Row]) -> Answer {
        let WindowPlan {
            mut ids,
            primary,
            start,
            total,
            offset,
            unchanged,
        } = plan;
        let scope = required(args, "view")?;
        let overview = is_overview(scope);
        let query = get(args, "query");
        let windows = self.windows.get().ok_or("missing window plan")?;
        let mut data = self.header.clone();
        // Full projections order linked attempts and transmissions before
        // linked skill metadata. Use the same order for multipart boundaries.
        if !evidence.is_empty() {
            ids.splice(
                primary..primary,
                self.rows.len()..self.rows.len() + evidence.len(),
            );
        }
        // A complete cached projection still contains the original records.
        // Reduce them before computing continuation boundaries, just like SQL.
        let reduced = if self.selection.is_none() && matches!(scope, "roster" | "schedule_options")
        {
            let rows = ids
                .iter()
                .map(|&i| super::choices::reduce(&self.rows[i], scope == "roster"))
                .collect::<Answer<Vec<_>>>()?;
            ids = (0..rows.len()).collect();
            Some(rows)
        } else {
            None
        };
        let row_at = |i: usize| {
            if let Some(rows) = &reduced {
                &rows[i]
            } else if i < self.rows.len() {
                &self.rows[i]
            } else {
                &evidence[i - self.rows.len()]
            }
        };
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
        // Notification membership is requested only after explicit opt-in.
        // Never put message text into the identity list or repeat it on polls.
        let alerts = if scope == "dashboard_alerts" && !unchanged && first == 0 {
            let ids = if let Some(ids) = &windows.unread_ids {
                json!(ids)
            } else {
                Value::Array(
                    windows
                        .overview
                        .iter()
                        .map(|&id| &self.rows[id])
                        .filter(|row| row.path == "/messages")
                        .map(|r| json!(r.id()))
                        .collect(),
                )
            };
            bytes = serde_json::to_vec(&ids).map_err(err)?.len();
            if bytes > PAGE_BYTES {
                return Err("request too large".into());
            }
            Some(ids)
        } else {
            None
        };
        let mut end = first;
        let mut blocked = Vec::new();
        let mut failures = Vec::new();
        for &id in &ids[first..] {
            let row = row_at(id);
            let flag = if overview && windows.blocked.contains(&id) {
                Some(&mut blocked)
            } else if overview && windows.failures.contains(&id) {
                Some(&mut failures)
            } else {
                None
            };
            bytes += row.cost;
            if flag.is_some() {
                bytes += serde_json::to_vec(row.id()).map_err(err)?.len() + 1;
            }
            if bytes > PAGE_BYTES {
                if end == first {
                    return Err("request too large".into());
                }
                break;
            }
            if let Some(items) = flag {
                items.push(row.id());
            }
            end += 1;
        }
        Self::append(&mut data, ids[first..end].iter().map(|&i| row_at(i)))?;
        if scope == "settings" {
            super::settings::trim(&mut data, &self.rows);
        }
        data["window"] = json!({"scope":scope,"token":self.generation,"total":total,"offset":start,
            "open_tasks":windows.open,"unchanged":unchanged,"blocked":blocked,"failures":failures});
        if overview && scope != "overview" {
            data["window"]["unread"] = json!(windows.unread);
            if let Some(ids) = alerts {
                data["window"]["unread_ids"] = ids;
            }
        }
        if end < ids.len() {
            data["window"]["more"] = json!(format!("{}.{}", key(), end));
        }
        Ok(data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(id: &str, title: &str) -> Task {
        Task {
            id: id.into(),
            title: title.into(),
            status: "open".into(),
            ..Task::default()
        }
    }

    fn fixture(tasks: &[Task], version: i64) -> Answer<Projection> {
        let mut header = Company::default().view()?;
        header["agents"] = json!([{"id":"owner","name":"shared agent"}]);
        header["runs"] =
            json!([{"id":"failed","task":"one","status":"failed","text":"shared run"}]);
        header["messages"] = json!([{"id":"message","text":"shared message","ack":false}]);
        header["notes"] = json!([{"id":"memo","text":"shared note","status":"active"}]);
        Projection::build(
            header,
            tasks.to_vec(),
            vec![],
            vec![],
            format!("lab.{version}.2026-03.2"),
            2,
        )
    }

    fn window(p: &Projection, view: &str, term: &str) -> Answer {
        let mut args = Args::from([("view".into(), view.into())]);
        if !term.is_empty() {
            args.insert("query".into(), term.into());
        }
        p.window(&args, false)
    }

    fn anchor(p: &Projection) -> Arc<str> {
        p.windows
            .get()
            .unwrap()
            .search
            .get()
            .unwrap()
            .0
            .interned("shared note")
    }

    fn compare(p: &Projection, tasks: &[Task], version: i64) -> Answer<()> {
        let cold = fixture(tasks, version)?;
        assert_eq!(p.offsets, cold.offsets);
        for page in 0..cold.offsets.len() {
            assert_eq!(
                p.page("lab", version, 2, page, false)?,
                cold.page("lab", version, 2, page, false)?
            );
        }
        for (view, query) in [
            ("overview", ""),
            ("work", ""),
            ("search", "shared"),
            ("work", "previous"),
            ("search", "changed"),
            ("search", "added"),
            ("activity", "run"),
            ("memory", "shared"),
        ] {
            assert_eq!(
                window(p, view, query)?,
                window(&cold, view, query)?,
                "{view} {query}"
            );
        }
        Ok(())
    }

    #[test]
    fn task_patch_reuses_index_and_matches_a_cold_projection() -> Answer<()> {
        let mut tasks = vec![
            task("one", "shared previous"),
            task("two", "shared dependent"),
        ];
        tasks[1].dependencies = "one".into();
        let mut p = fixture(&tasks, 1)?;
        assert_eq!(window(&p, "search", "shared")?["window"]["total"], 6);
        let shared = anchor(&p);
        let overview = window(&p, "overview", "")?;
        assert_eq!(overview["window"]["blocked"], json!(["two"]));
        assert_eq!(overview["window"]["failures"], json!(["failed"]));

        tasks[0].title = "shared changed".into();
        assert!(p.patch_tasks(vec![(0, tasks[0].clone())], "lab.2.2026-03.2".into(), 2)?);
        assert!(Arc::ptr_eq(&shared, &anchor(&p)));
        compare(&p, &tasks, 2)?;

        // Updates may arrive in any order. Appends move all later groups.
        tasks[0].status = "done".into();
        tasks.push(task("three", "shared added"));
        tasks.push(task("four", "last added"));
        let changes = [3, 0, 2]
            .into_iter()
            .map(|i| (i, tasks[i].clone()))
            .collect();
        assert!(p.patch_tasks(changes, "lab.3.2026-03.2".into(), 2)?);
        assert!(Arc::ptr_eq(&shared, &anchor(&p)));
        let overview = window(&p, "overview", "")?;
        assert_eq!(overview["window"]["blocked"], json!([]));
        assert_eq!(overview["window"]["failures"], json!([]));
        compare(&p, &tasks, 3)
    }

    #[tokio::test]
    async fn concurrent_reader_keeps_the_old_generation_while_another_desk_writes() -> Answer<()> {
        let root = tempfile::tempdir().unwrap();
        let desk = Desk::at(root.path().to_owned(), || 100).await?;
        let writer = Desk::at(root.path().to_owned(), || 100).await?;
        let mut state = Company::create("lab", &Args::from([("template".into(), "demo".into())]))?;
        state
            .data
            .tasks
            .extend((0..128).map(|i| task(&format!("row-{i}"), "shared note")));
        desk.save("lab", 0, &mut state, "init", "owner", 100)
            .await?;
        let search = |term: &str| {
            Args::from([
                ("view".into(), "work".into()),
                ("query".into(), term.into()),
            ])
        };
        let edit = |title: &str| Request {
            workspace: "lab".into(),
            action: "task".into(),
            args: Args::from([
                ("id".into(), "row-111".into()),
                ("title".into(), title.into()),
            ]),
        };
        let first = desk.snapshot_page("lab", &search("shared note")).await?;
        assert_eq!(first["window"]["total"], 128);
        let before = anchor(desk.pages.lock().await.as_deref().unwrap());
        writer.call(edit("replacement")).await?;
        let second = desk.snapshot_page("lab", &search("replacement")).await?;
        assert_eq!(second["tasks"][0]["id"], "row-111");
        let reader = desk.pages.lock().await.clone().unwrap();
        assert!(Arc::ptr_eq(&before, &anchor(&reader)));
        writer.call(edit("new title")).await?;
        let third = desk.snapshot_page("lab", &search("new title")).await?;
        assert_eq!(third["tasks"][0]["id"], "row-111");
        assert_ne!(third["window"]["token"], second["window"]["token"]);
        assert_eq!(window(&reader, "work", "replacement")?, second);
        assert!(!Arc::ptr_eq(
            &before,
            &anchor(desk.pages.lock().await.as_deref().unwrap())
        ));
        Ok(())
    }

    #[test]
    fn handoff_patch_rejects_gaps_reordering_and_identity_collisions() -> Answer<()> {
        let message = |id: &str| Message {
            id: id.into(),
            ack: true,
            ..Default::default()
        };
        for (total, delta) in [
            (0, vec![]),
            (2, vec![]),
            (2, vec![(0, message("other"))]),
            (3, vec![(2, message("new"))]),
            (2, vec![(1, message("message"))]),
            (3, vec![(1, message("new")), (2, message("new"))]),
            (2, vec![(1, message("new")), (0, message("message"))]),
        ] {
            let mut view = fixture(&[], 1)?;
            let before = window(&view, "search", "shared")?;
            assert!(!view.patch_messages(delta, total, 2)?);
            assert_eq!(window(&view, "search", "shared")?, before);
        }
        Ok(())
    }

    #[tokio::test]
    async fn first_and_coalesced_handoffs_keep_existing_postings_and_atomic_generations()
    -> Answer<()> {
        let root = tempfile::tempdir().unwrap();
        let desk = Desk::at(root.path().to_owned(), || 100).await?;
        let writer = Desk::at(root.path().to_owned(), || 100).await?;
        let mut state = Company::create("lab", &Args::from([("template".into(), "blank".into())]))?;
        state.data.tasks = (0..128)
            .map(|i| task(&format!("t{i}"), "shared note"))
            .collect();
        state.data.tasks[0].owner = "source".into();
        for id in ["source", "recipient"] {
            state.data.agents.push(Agent {
                id: id.into(),
                kind: "agent".into(),
                status: "active".into(),
                ..Default::default()
            });
        }
        state.data.notes.push(Note {
            id: "later".into(),
            text: "after the insertion".into(),
            status: "active".into(),
            ..Default::default()
        });
        desk.save("lab", 0, &mut state, "init", "owner", 100)
            .await?;
        let query = |term: &str| {
            Args::from([
                ("view".into(), "search".into()),
                ("query".into(), term.into()),
            ])
        };
        let handoff = |who: &str, text: &str| Request {
            workspace: "lab".into(),
            action: "handoff".into(),
            args: Args::from([
                ("task".into(), "t0".into()),
                ("agent".into(), who.into()),
                ("text".into(), text.into()),
            ]),
        };
        let before = desk.snapshot_page("lab", &query("source")).await?;
        assert_eq!(before["tasks"][0]["id"], "t0");
        let retained = anchor(desk.pages.lock().await.as_deref().unwrap());
        writer.call(handoff("recipient", "first Straße")).await?;
        let head = desk
            .snapshot_page("lab", &Args::from([("view".into(), "dashboard".into())]))
            .await?;
        assert_eq!(head["window"]["unread"], 1);
        let after = desk.snapshot_page("lab", &query("recipient")).await?;
        assert_eq!(after["tasks"][0]["owner"], "recipient");
        assert_eq!(after["messages"][0]["text"], "first Straße");
        assert_eq!(after["tasks"][0]["status"], "claimed");
        assert_eq!(after["window"]["token"], head["window"]["token"]);
        assert!(
            desk.snapshot_page("lab", &query("source")).await?["tasks"]
                .as_array()
                .unwrap()
                .is_empty()
        );
        assert!(Arc::ptr_eq(
            &retained,
            &anchor(desk.pages.lock().await.as_deref().unwrap())
        ));
        // A message created and acknowledged between two reads must still
        // be inserted, and sort behind the next unread handoff.
        writer.call(handoff("recipient", "second Straße")).await?;
        let all = writer
            .snapshot_page("lab", &Args::from([("view".into(), "handoffs".into())]))
            .await?;
        let id = all["messages"][1]["id"].as_str().unwrap();
        writer
            .call(Request {
                workspace: "lab".into(),
                action: "ack".into(),
                args: Args::from([("id".into(), id.into())]),
            })
            .await?;
        writer.call(handoff("source", "third Straße")).await?;
        let hits = desk.snapshot_page("lab", &query("strasse")).await?;
        assert_eq!(hits["messages"][1]["text"], "third Straße");
        assert_eq!(hits["messages"][2]["id"], id);
        assert_eq!(hits["messages"][2]["ack"], true);
        assert_eq!(
            desk.snapshot_page("lab", &query("after the insertion"))
                .await?["notes"][0]["id"],
            "later"
        );
        let current = desk.snapshot_page("lab", &query("source")).await?;
        assert_eq!(current["tasks"][0]["owner"], "source");
        assert!(Arc::ptr_eq(
            &retained,
            &anchor(desk.pages.lock().await.as_deref().unwrap())
        ));
        let reader = desk.pages.lock().await.clone().unwrap();
        writer.call(handoff("recipient", "fourth Straße")).await?;
        let updated = desk.snapshot_page("lab", &query("source")).await?;
        assert!(updated["tasks"].as_array().unwrap().is_empty());
        assert_eq!(window(&reader, "search", "source")?, current);
        assert!(!Arc::ptr_eq(
            &retained,
            &anchor(desk.pages.lock().await.as_deref().unwrap())
        ));
        Ok(())
    }

    #[tokio::test]
    async fn acknowledgement_keeps_postings_and_reorders_only_the_message_group() -> Answer<()> {
        let root = tempfile::tempdir().unwrap();
        let desk = Desk::at(root.path().to_owned(), || 100).await?;
        let writer = Desk::at(root.path().to_owned(), || 100).await?;
        let mut state = Company::create("lab", &Args::from([("template".into(), "blank".into())]))?;
        state.data.tasks.push(task("one", "shared note"));
        state.data.messages = (0..200)
            .map(|i| Message {
                id: format!("msg-{i}"),
                ack: i % 3 == 0,
                text: "shared Straße".into(),
                ..Default::default()
            })
            .collect();
        desk.save("lab", 0, &mut state, "init", "owner", 100)
            .await?;
        let query = |term: &str| {
            Args::from([
                ("view".into(), "search".into()),
                ("query".into(), term.into()),
            ])
        };
        let ack = |id: &str| Request {
            workspace: "lab".into(),
            action: "ack".into(),
            args: Args::from([("id".into(), id.into())]),
        };
        let first = desk.snapshot_page("lab", &query("strasse")).await?;
        assert_eq!(first["messages"][0]["id"], "msg-1");
        let before = anchor(desk.pages.lock().await.as_deref().unwrap());
        writer.call(ack("msg-2")).await?;
        writer.call(ack("msg-1")).await?;
        // A dashboard refresh arrives before the next search in the desktop.
        let dashboard = desk
            .snapshot_page("lab", &Args::from([("view".into(), "dashboard".into())]))
            .await?;
        assert_eq!(dashboard["window"]["unread"], 131);
        assert_eq!(dashboard["messages"][0]["id"], "msg-4");
        let next = desk.snapshot_page("lab", &query("straße")).await?;
        assert_eq!(next["messages"][0]["id"], "msg-4");
        let mut late = query("straße");
        late.insert("offset".into(), "131".into());
        let archive = desk.snapshot_page("lab", &late).await?;
        for i in 0..4 {
            assert_eq!(archive["messages"][i]["id"], format!("msg-{i}"));
            assert_eq!(archive["messages"][i]["ack"], true);
        }
        let matches = desk.snapshot_page("lab", &query("msg-1")).await?;
        assert!(
            matches["messages"]
                .as_array()
                .unwrap()
                .iter()
                .all(|m| m["ack"] == false)
        );
        assert!(Arc::ptr_eq(
            &before,
            &anchor(desk.pages.lock().await.as_deref().unwrap())
        ));
        // A reader holding the old projection prevents in-place mutation.
        let reader = desk.pages.lock().await.clone().unwrap();
        writer.call(ack("msg-4")).await?;
        let newer = desk.snapshot_page("lab", &query("strasse")).await?;
        assert_eq!(newer["messages"][0]["id"], "msg-5");
        assert_eq!(window(&reader, "search", "strasse")?, next);
        assert!(!Arc::ptr_eq(
            &before,
            &anchor(desk.pages.lock().await.as_deref().unwrap())
        ));
        Ok(())
    }

    #[tokio::test]
    async fn cold_known_alert_poll_skips_id_list_without_poisoning_next_baseline() -> Answer<()> {
        let root = tempfile::tempdir().unwrap();
        let desk = Desk::at(root.path().to_owned(), || 100).await?;
        let mut state = Company::create("lab", &Args::from([("template".into(), "blank".into())]))?;
        state.data.messages = (0..200)
            .map(|i| Message {
                id: format!("m{i}"),
                ..Default::default()
            })
            .collect();
        desk.save("lab", 0, &mut state, "init", "owner", 100)
            .await?;
        let fields = Args::from([("view".into(), "dashboard_alerts".into())]);
        let mut poll = fields.clone();
        let token = desk.snapshot_page("lab", &fields).await?["window"]["token"]
            .as_str()
            .unwrap()
            .to_owned();
        poll.insert("known".into(), token);
        let cold = Desk::at(root.path().to_owned(), || 100).await?;
        let reply = cold.snapshot_page("lab", &poll).await?;
        assert_eq!(reply["window"]["unchanged"], true);
        assert_eq!(reply["window"]["unread"], 200);
        assert!(reply["window"].get("unread_ids").is_none());
        let cache = cold.pages.lock().await.clone().unwrap();
        assert!(cache.windows.get().unwrap().unread_ids.is_none());
        let reply = cold.snapshot_page("lab", &fields).await?;
        assert_eq!(reply["window"]["unread_ids"].as_array().unwrap().len(), 200);
        let baseline = cold.pages.lock().await.clone().unwrap();
        cold.snapshot_page("lab", &Args::from([("view".into(), "handoffs".into())]))
            .await?;
        cold.snapshot_page("lab", &poll).await?;
        assert!(Arc::ptr_eq(
            &baseline,
            cold.pages.lock().await.as_ref().unwrap()
        ));
        Ok(())
    }

    #[tokio::test]
    async fn global_run_changes_keep_postings_and_resolve_evidence_at_the_new_revision()
    -> Answer<()> {
        use crate::execution::{Attempt, Outcome};
        let root = tempfile::tempdir().unwrap();
        let reader = Desk::at(root.path().to_owned(), || 100).await?;
        let writer = Desk::at(root.path().to_owned(), || 100).await?;
        let mut state = Company::create("lab", &Args::from([("template".into(), "blank".into())]))?;
        state.data.tasks = (0..128)
            .map(|i| task(&format!("t{i}"), "unchanged"))
            .collect();
        state.data.notes.push(Note {
            id: "memo".into(),
            text: "shared note".into(),
            status: "active".into(),
            ..Default::default()
        });
        state.data.messages.push(Message {
            id: "prior".into(),
            text: "Straße".into(),
            ..Default::default()
        });
        writer
            .save("lab", 0, &mut state, "init", "owner", 100)
            .await?;
        let query = |term: &str| {
            Args::from([
                ("view".into(), "search".into()),
                ("query".into(), term.into()),
            ])
        };
        reader.snapshot_page("lab", &query("shared note")).await?;
        let original = anchor(reader.pages.lock().await.as_deref().unwrap());

        // The first run goes between tasks and messages. Advance across a
        // dashboard poll, then coalesce appends in all three groups.
        let mut run = Run {
            id: "newest".into(),
            task: "t0".into(),
            status: "queued".into(),
            ..Default::default()
        };
        state.data.runs.push(run.clone());
        state.data.used = 1;
        writer
            .save("lab", 1, &mut state, "start", "owner", 100)
            .await?;
        reader
            .snapshot_page("lab", &Args::from([("view".into(), "dashboard".into())]))
            .await?;
        let queued = reader.snapshot_page("lab", &query("queued")).await?;
        assert_eq!(queued["runs"][0]["id"], "newest");
        assert_eq!(queued["used"], 1);
        assert!(Arc::ptr_eq(
            &original,
            &anchor(reader.pages.lock().await.as_deref().unwrap())
        ));

        run.status = "succeeded".into();
        run.decision = "pending".into();
        run.text = "Straße draft".into();
        for number in [1, 2] {
            run.attempt = number;
            let mut a = Attempt::start(&run, 100, format!("digest-{number}"));
            a.finish(
                101,
                if number == 1 {
                    Outcome::Failed
                } else {
                    Outcome::Succeeded
                },
            )?;
            state.attempts.push(a);
        }
        state
            .transmissions
            .insert(run.id.clone(), json!({"proof":"original"}));
        state.data.runs[0] = run.clone();
        state.data.runs.push(Run {
            id: "later".into(),
            text: "Straße later".into(),
            ..Default::default()
        });
        state.data.tasks.push(task("added", "Straße"));
        state.data.messages[0].ack = true;
        state.data.messages.push(Message {
            id: "later-message".into(),
            text: "Straße".into(),
            ..Default::default()
        });
        writer
            .save("lab", 2, &mut state, "tick", "owner", 101)
            .await?;
        let hits = reader.snapshot_page("lab", &query("strasse")).await?;
        assert_eq!(hits["window"]["total"], 5);
        assert_eq!(hits["runs"][0]["id"], "later");
        assert_eq!(hits["runs"][1]["id"], "newest");
        assert_eq!(hits["messages"][0]["id"], "later-message");
        assert_eq!(hits["attempts"], json!([state.attempts[1]]));
        assert_eq!(hits["transmissions"]["newest"]["proof"], "original");
        assert_eq!(
            reader.snapshot_page("lab", &query("queued")).await?["window"]["total"],
            0
        );
        assert!(Arc::ptr_eq(
            &original,
            &anchor(reader.pages.lock().await.as_deref().unwrap())
        ));

        state.data.runs[0].decision = "approved".into();
        writer
            .save("lab", 3, &mut state, "decide", "owner", 102)
            .await?;
        let approved = reader.snapshot_page("lab", &query("approved")).await?;
        assert_eq!(approved["attempts"], hits["attempts"]);
        assert_eq!(
            reader.snapshot_page("lab", &query("pending")).await?["runs"],
            json!([])
        );
        // A transmission can change independently of the indexed run.
        state
            .transmissions
            .insert(run.id.clone(), json!({"proof":"current"}));
        writer
            .save("lab", 4, &mut state, "proof", "owner", 103)
            .await?;
        let latest = reader.snapshot_page("lab", &query("approved")).await?;
        assert_eq!(latest["transmissions"]["newest"]["proof"], "current");
        assert!(Arc::ptr_eq(
            &original,
            &anchor(reader.pages.lock().await.as_deref().unwrap())
        ));

        // A simultaneous visibility change cannot reuse the stale postings.
        state.data.notes[0].status = "deleted".into();
        state.data.runs[0].decision = "changes".into();
        writer
            .save("lab", 5, &mut state, "update", "owner", 104)
            .await?;
        assert_eq!(
            reader.snapshot_page("lab", &query("shared note")).await?["window"]["total"],
            0
        );
        assert_eq!(
            reader.snapshot_page("lab", &query("changes")).await?["runs"][0]["id"],
            "newest"
        );
        Ok(())
    }

    #[test]
    fn run_patches_reject_truncation_gaps_duplicates_and_replaced_ids() -> Answer<()> {
        let run = |id: &str| Run {
            id: id.into(),
            ..Default::default()
        };
        for (total, edits) in [
            (0, vec![]),
            (2, vec![]),
            (1, vec![(0, "other")]),
            (2, vec![(1, "prior")]),
            (3, vec![(2, "last")]),
            (3, vec![(1, "new"), (2, "new")]),
            (2, vec![(1, "")]),
        ] {
            let mut p = Projection::build(
                Company::default().view()?,
                vec![],
                vec![run("prior")],
                vec![],
                "lab.1.2026-03.100".into(),
                100,
            )?;
            p.selection = Some(Selection::Search);
            let mut scratch = Vec::new();
            let rows = edits
                .into_iter()
                .map(|(i, id)| Ok((i, Row::typed("/runs", run(id), &mut scratch, Payload::Run)?)));
            assert!(!p.patch_history("/runs", rows, total, 100)?);
            assert_eq!(p.rows[0].id(), "prior");
        }
        Ok(())
    }

    #[tokio::test]
    async fn activity_search_caches_primary_rows_and_fetches_only_page_evidence() -> Answer<()> {
        use crate::execution::Attempt;
        let root = tempfile::tempdir().unwrap();
        let desk = Desk::at(root.path().to_owned(), || 100).await?;
        let mut state = Company::create("lab", &Args::from([("template".into(), "blank".into())]))?;
        for i in 0..103 {
            let mut run = Run {
                id: format!("r-{i}"),
                text: format!("archived draft {i}"),
                ..Default::default()
            };
            for number in 1..=2 {
                run.attempt = number;
                state
                    .attempts
                    .push(Attempt::start(&run, 100, String::new()));
            }
            state.transmissions.insert(run.id.clone(), json!({"at":i}));
            state.data.runs.push(run);
        }
        desk.save("lab", 0, &mut state, "init", "owner", 100)
            .await?;
        for (request, first, runs, attempts) in [
            (json!({"view":"activity"}), "r-102", 50, 50),
            (json!({"view":"run","record":"r-1"}), "r-1", 1, 2),
            (json!({"view":"run","record":"r-101"}), "r-101", 1, 2),
            (json!({"view":"activity","offset":"200"}), "r-2", 3, 3),
            (
                json!({"view":"activity","query":"archived draft 64"}),
                "r-64",
                103,
                0,
            ),
            (
                json!({"view":"search","query":"archived draft 65"}),
                "r-65",
                103,
                0,
            ),
        ] {
            let reply = desk
                .snapshot_page("lab", &serde_json::from_value(request).unwrap())
                .await?;
            assert_eq!(reply["runs"][0]["id"], first);
            let guard = desk.pages.lock().await;
            let p = guard.as_ref().unwrap();
            let count = |path| p.rows.iter().filter(|row| row.path == path).count();
            assert_eq!(count("/runs"), runs);
            assert_eq!(count("/attempts"), attempts);
            assert!(p.selection.is_some());
            if runs == 103 {
                assert_eq!(count("/transmissions"), 0);
                assert_eq!(reply["attempts"].as_array().unwrap().len(), 1);
                assert_eq!(reply["attempts"][0]["run"], first);
                assert_eq!(reply["attempts"][0]["number"], 2);
                assert_eq!(reply["transmissions"].as_object().unwrap().len(), 1);
                assert!(reply["transmissions"][first].is_object());
            } else {
                assert_eq!(count("/transmissions"), runs);
            }
        }
        let cached = desk.pages.lock().await.clone().unwrap();
        for args in [
            json!({"view":"overview"}),
            json!({"view":"run","record":"r-91"}),
            json!({"view":"activity","query":"archived draft 21"}),
        ] {
            desk.snapshot_page("lab", &serde_json::from_value(args).unwrap())
                .await?;
            assert!(Arc::ptr_eq(
                &cached,
                desk.pages.lock().await.as_ref().unwrap()
            ));
        }
        let complete = desk
            .snapshot_page("lab", &Args::from([("page_size".into(), "100".into())]))
            .await?;
        assert_eq!(complete["runs"].as_array().unwrap().len(), 100);
        let guard = desk.pages.lock().await;
        let full = guard.as_ref().unwrap();
        assert!(full.selection.is_none());
        assert_eq!(
            full.rows.iter().filter(|r| r.path == "/attempts").count(),
            206
        );
        assert_eq!(
            full.rows
                .iter()
                .filter(|r| r.path == "/transmissions")
                .count(),
            103
        );
        Ok(())
    }

    #[tokio::test]
    async fn partial_cache_never_answers_a_different_window_or_full_page() -> Answer<()> {
        let root = tempfile::tempdir().unwrap();
        let desk = Desk::at(root.path().to_owned(), || 100).await?;
        let mut state = Company::create("lab", &Args::from([("template".into(), "blank".into())]))?;
        state.data.tasks = (0..135)
            .map(|i| task(&format!("row-{i}"), &format!("title {i}")))
            .collect();
        desk.save("lab", 0, &mut state, "init", "owner", 100)
            .await?;
        for (request, count, first) in [
            (json!({"view":"overview"}), 6, "row-0"),
            (json!({"view":"task","record":"row-122"}), 1, "row-122"),
            (json!({"view":"task","record":"row-16"}), 1, "row-16"),
            (json!({"view":"work","offset":"100"}), 35, "row-100"),
            (json!({"view":"work","offset":"0"}), 50, "row-0"),
            (json!({"view":"overview"}), 6, "row-0"),
            (json!({"page_size":"100"}), 135, "row-0"),
            (json!({"view":"work","query":"title 133"}), 135, "row-133"),
        ] {
            let reply = desk
                .snapshot_page("lab", &serde_json::from_value(request).unwrap())
                .await?;
            assert_eq!(reply["tasks"][0]["id"], first);
            let guard = desk.pages.lock().await;
            let projection = guard.as_ref().unwrap();
            assert_eq!(
                projection
                    .rows
                    .iter()
                    .filter(|r| r.path == "/tasks")
                    .count(),
                count
            );
        }
        Ok(())
    }

    #[test]
    fn cold_task_rows_preserve_json_cost_all_fields_and_lazy_search() -> Answer<()> {
        let t = Task {
            id: "café".into(),
            title: "line\n\t\"quoted\"".into(),
            owner: "owner".into(),
            priority: "high".into(),
            due: "2026-03-26".into(),
            criteria: "back\\slash and \u{1} control".into(),
            dependencies: "blocked".into(),
            branch: "local".into(),
            link: "reference".into(),
            collaborators: "second".into(),
            status: "claimed".into(),
        };
        let p = fixture(std::slice::from_ref(&t), 7)?;
        let value = json!(t);
        assert!(matches!(p.rows[0].payload, Payload::Task(_)));
        assert_eq!(
            p.rows[0].cost,
            serde_json::to_vec(&value).unwrap().len() + 8
        );
        let overview = window(&p, "overview", "")?;
        assert_eq!(overview["tasks"][0], value);
        assert_eq!(overview["window"]["blocked"], json!([t.id]));
        assert!(p.windows.get().unwrap().search.get().is_none());
        for field in value.as_object().unwrap().values() {
            let hits = window(&p, "work", field.as_str().unwrap())?;
            assert_eq!(hits["tasks"][0], value);
        }
        Ok(())
    }

    #[test]
    fn task_cost_change_moves_the_byte_boundary_without_a_row_count_change() -> Answer<()> {
        let tasks = [task("one", "original"), task("two", "small")];
        let mut p = fixture(&tasks, 1)?;
        // Model a nearly full page without allocating a large test string.
        p.rows[0].cost = PAGE_BYTES - 512;
        p.offsets = Projection::offsets(&p.rows, 2);
        assert_eq!(p.offsets[1], 2);
        let larger = task("two", &"x".repeat(512));
        assert!(p.patch_tasks(vec![(1, larger)], "lab.2.2026-03.2".into(), 2)?);
        assert_eq!(p.offsets[1], 1);
        assert!(p.patch_tasks(vec![(1, tasks[1].clone())], "lab.3.2026-03.2".into(), 2)?);
        assert_eq!(p.offsets[1], 2);
        Ok(())
    }

    #[test]
    fn incompatible_or_incomplete_patches_leave_snapshot_untouched() -> Answer<()> {
        let tasks = [task("one", "previous")];
        let mut p = fixture(&tasks, 5)?;
        assert_eq!(p.delta_base("lab", "2026-03", 2, 6), Some(5));
        assert_eq!(p.delta_base("other", "2026-03", 2, 6), None);
        assert_eq!(p.delta_base("lab", "2026-04", 2, 6), None);
        assert_eq!(p.delta_base("lab", "2026-03", 100, 6), None);
        assert_eq!(p.delta_base("lab", "2026-03", 2, 5), None);
        assert_eq!(p.delta_base("lab", "2026-03", 2, 4), None);
        for invalid in [
            vec![(0, task("other", "replacement"))],
            vec![(1, task("one", "duplicate"))],
            vec![(0, task("one", "first")), (0, task("one", "second"))],
            vec![(0, task("one", "changed")), (2, task("gap", "skipped"))],
        ] {
            assert!(!p.patch_tasks(invalid, "invalid".into(), 2)?);
            compare(&p, &tasks, 5)?;
        }
        Ok(())
    }
}
