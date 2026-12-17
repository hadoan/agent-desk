//! One redacted owner projection per local Desk. The SQLite generation is
//! checked on every request, including requests made by a different broker.
mod choices;
mod index;
mod settings;
mod windows;
use super::*;
use crate::selection::{LIMIT, OVERVIEW_TASKS, Selection, blocked, page_start};
use crate::store::WindowData;
use std::sync::Arc;
use tokio::sync::Mutex;

fn is_overview(scope: &str) -> bool {
    matches!(scope, "overview" | "dashboard" | "dashboard_alerts")
}

fn selection(args: &Args, known_generation: bool) -> Option<Selection> {
    let offset = || {
        args.get("offset")
            .map(|s| s.parse::<u32>())
            .transpose()
            .ok()
            .map(|n| n.unwrap_or(0) as usize)
    };
    match get(args, "view") {
        "overview" => Some(Selection::Overview),
        "dashboard" => Some(Selection::Dashboard { alerts: false }),
        // An unchanged poll and continuation parts never send alert IDs.
        // On a cache miss the compact dashboard already has all their data.
        "dashboard_alerts" => Some(Selection::Dashboard {
            alerts: !known_generation,
        }),
        "task" => Some(Selection::Task(args.get("record")?.clone())),
        "note" => Some(Selection::Note(args.get("record")?.clone())),
        "roster" => Some(Selection::Roster(args.get("record").cloned())),
        "schedule_options" => Some(Selection::ScheduleOptions),
        "skills" => Some(Selection::Skills),
        "outbox" => Some(Selection::Outbox),
        "workflows" => Some(Selection::Workflows),
        "settings" => Some(Selection::Settings),
        "memory" => Some(Selection::Memory),
        "run" => Some(Selection::Run(args.get("record")?.clone())),
        "work" if get(args, "query").is_empty() => Some(Selection::Work(offset()?)),
        "activity" if get(args, "query").is_empty() => Some(Selection::Activity(offset()?)),
        "activity" => Some(Selection::RunSearch),
        "inbox" => Some(Selection::Inbox),
        "handoffs" if get(args, "query").is_empty() => Some(Selection::Handoffs(offset()?)),
        "handoffs" => Some(Selection::HandoffSearch),
        "search" => Some(Selection::Search),
        _ => None,
    }
}

pub(super) type Cache = Arc<Mutex<Option<Arc<Projection>>>>;
pub(super) struct Projection {
    generation: String,
    // Selective windows stay scoped to the requested page, detail or index.
    selection: Option<Selection>,
    windows: std::sync::OnceLock<windows::Windows>,
    header: Value,
    rows: Vec<Row>,
    offsets: Vec<usize>,
}
struct Row {
    cost: usize,
    path: &'static str,
    key: Option<String>,
    payload: Payload,
}

// Keep high-volume primary records typed until a matching page is rendered.
// Only the scoped search projections use typed run and message rows.
enum Payload {
    Task(Box<Task>),
    Run(Box<Run>),
    Message(Box<Message>),
    Json(Value),
}
const PAGE_BYTES: usize = 8 * 1024 * 1024;
impl Row {
    fn new(path: &'static str, key: Option<String>, value: Value) -> Answer<Self> {
        let cost = serde_json::to_vec(&value).map_err(err)?.len()
            + key.as_ref().map_or(0, |k| 6 * k.len())
            + 8;
        if cost > PAGE_BYTES {
            return Err("invalid snapshot record size".into());
        }
        Ok(Self {
            cost,
            path,
            key,
            payload: Payload::Json(value),
        })
    }

    fn task(task: Task, scratch: &mut Vec<u8>) -> Answer<Self> {
        Self::typed("/tasks", task, scratch, Payload::Task)
    }

    fn typed<T: serde::Serialize>(
        path: &'static str,
        item: T,
        scratch: &mut Vec<u8>,
        wrap: fn(Box<T>) -> Payload,
    ) -> Answer<Self> {
        scratch.clear();
        serde_json::to_writer(&mut *scratch, &item).map_err(err)?;
        let cost = scratch.len() + 8;
        if cost > PAGE_BYTES {
            return Err("invalid snapshot record size".into());
        }
        Ok(Self {
            path,
            key: None,
            cost,
            payload: wrap(Box::new(item)),
        })
    }

    fn json(&self) -> std::borrow::Cow<'_, Value> {
        match &self.payload {
            Payload::Json(v) => std::borrow::Cow::Borrowed(v),
            Payload::Task(t) => std::borrow::Cow::Owned(json!(t)),
            Payload::Run(r) => std::borrow::Cow::Owned(json!(r)),
            Payload::Message(m) => std::borrow::Cow::Owned(json!(m)),
        }
    }

    fn acknowledged(&self) -> bool {
        match &self.payload {
            Payload::Message(m) => m.ack,
            _ => self.json()["ack"] == true,
        }
    }

    fn id(&self) -> &str {
        match &self.payload {
            Payload::Json(v) => v["id"].as_str().unwrap_or_default(),
            Payload::Task(t) => &t.id,
            Payload::Run(r) => &r.id,
            Payload::Message(m) => &m.id,
        }
    }
}

// Keep the shape of the existing snapshot on each page. Preserve complete
// individual records, including nested workflow steps and manifest files.
const COLLECTIONS: &[&str] = &[
    "/tasks",
    "/runs",
    "/attempts",
    "/messages",
    "/notes",
    "/skills",
    "/agents",
    "/schedules",
    "/grants",
    "/review_dates",
    "/retention",
    "/note_versions",
    "/engineering/tickets",
    "/toolReceipts",
    "/localGrants",
    "/connections",
    "/transmissions",
    "/reviewedSkills",
    "/snapshotPins",
    "/skillChecks",
    "/skillBindings",
    "/manifests",
    "/policy/restrictions",
    "/board/flows",
    "/board/posts",
    "/spend/roles",
];

impl Projection {
    fn delta_base(&self, workspace: &str, month: &str, size: usize, version: i64) -> Option<i64> {
        // The global search projection has the complete task list. Only
        // that index and full projections can safely apply a task delta.
        if !matches!(self.selection, None | Some(Selection::Search)) {
            return None;
        }
        let prior = self.generation.split('.').nth(1)?.parse::<i64>().ok()?;
        (prior < version && self.generation == format!("{workspace}.{prior}.{month}.{size}"))
            .then_some(prior)
    }

    fn patch_messages(
        &mut self,
        messages: Vec<(usize, Message)>,
        total: usize,
        size: usize,
    ) -> Answer<bool> {
        let typed = self.selection == Some(Selection::Search);
        let mut scratch = Vec::new();
        let rows = messages.into_iter().map(|(position, message)| {
            let row = if typed {
                Row::typed("/messages", message, &mut scratch, Payload::Message)?
            } else {
                Row::new("/messages", None, json!(message))?
            };
            Ok((position, row))
        });
        self.patch_history("/messages", rows, total, size)
    }

    // Work backwards through the ordered collections so that an earlier
    // insertion never invalidates positions still waiting to be applied.
    fn patch_history(
        &mut self,
        path: &'static str,
        rows: impl ExactSizeIterator<Item = Answer<(usize, Row)>>,
        total: usize,
        size: usize,
    ) -> Answer<bool> {
        let start = self.rows.partition_point(|r| {
            r.path == "/tasks" || (path == "/messages" && matches!(r.path, "/runs" | "/attempts"))
        });
        let old_count = self.rows[start..].partition_point(|r| r.path == path);
        if total < old_count || total - old_count > rows.len() {
            return Ok(false);
        }
        if rows.len() == 0 {
            return Ok(true);
        }
        let end = start + old_count;
        let mut changed = Vec::with_capacity(rows.len());
        let mut appended = Vec::with_capacity(total - old_count);
        let mut edits = Vec::new();
        let mut resize = total != old_count;
        for item in rows {
            let (position, row) = item?;
            if position >= total
                || position > old_count + appended.len()
                || row.id().trim().is_empty()
            {
                return Ok(false);
            }
            let id = start + position;
            if changed.last().is_some_and(|&last| last >= id) {
                return Ok(false);
            }
            if position < old_count
                && (self.rows[id].id() != row.id() || path == "/messages" && !row.acknowledged())
            {
                return Ok(false);
            }
            if position < old_count {
                resize |= self.rows[id].cost != row.cost;
                edits.push((id, row));
            } else {
                appended.push(row);
            }
            changed.push(id);
        }
        if appended.len() != total - old_count {
            return Ok(false);
        }
        if !appended.is_empty() {
            let ids: std::collections::HashSet<_> = appended.iter().map(Row::id).collect();
            if ids.len() != appended.len()
                || self.rows[start..end].iter().any(|r| ids.contains(r.id()))
            {
                return Ok(false);
            }
        }
        for (id, row) in edits {
            self.rows[id] = row;
        }
        let added = appended.len();
        if added != 0 {
            self.rows.splice(end..end, appended);
        }
        if resize && self.selection.is_none() {
            self.offsets = Self::offsets(&self.rows, size);
        }
        if let Some(windows) = self.windows.get_mut() {
            if added != 0 {
                windows.rows_inserted(&self.rows, end, added, &changed);
            } else if path == "/messages" {
                windows.messages_changed(&self.rows, &changed);
            } else {
                windows.reindex(&self.rows, &changed);
            }
        }
        Ok(true)
    }

    // The cached projection has been taken out of the cache. Any failed
    // check discards it, including earlier changes in this same batch.
    fn apply_delta(
        &mut self,
        delta: crate::store::ProjectionDelta,
        next: String,
        size: usize,
        time: i64,
    ) -> Answer<bool> {
        if let Some(refresh) = delta.search {
            let crate::store::SearchRefresh {
                mut state,
                runs,
                run_count,
                task_count,
                open,
            } = *refresh;
            if self.selection != Some(Selection::Search) {
                return Ok(false);
            }
            // Compare only after owner masking. A visibility, knowledge,
            // workflow or skill-link change requires a fresh projection.
            Self::prepare_owner_view(&mut state);
            let data = Self::owner_header(&state, time)?;
            let fresh = Self::build(data, vec![], vec![], vec![], String::new(), size)?;
            let start = self
                .rows
                .partition_point(|r| matches!(r.path, "/tasks" | "/runs" | "/messages"));
            let tail = &self.rows[start..];
            if tail.len() != fresh.rows.len()
                || tail
                    .iter()
                    .zip(&fresh.rows)
                    .any(|(a, b)| a.path != b.path || a.key != b.key || a.json() != b.json())
            {
                return Ok(false);
            }
            self.header = fresh.header;
            if !self.patch_messages(delta.messages, delta.message_count, size)? {
                return Ok(false);
            }
            let mut scratch = Vec::new();
            let rows = runs.into_iter().map(|(position, run)| {
                let row = Row::typed("/runs", run, &mut scratch, Payload::Run)?;
                Ok((position, row))
            });
            if !self.patch_history("/runs", rows, run_count, size)? {
                return Ok(false);
            }
            return Ok(self.patch_tasks(delta.tasks, next, size)?
                && self.rows.partition_point(|r| r.path == "/tasks") == task_count
                && self
                    .windows
                    .get()
                    .is_some_and(|windows| windows.open_tasks() == open));
        }
        if !self.patch_messages(delta.messages, delta.message_count, size)? {
            return Ok(false);
        }
        self.header["paused"] = json!(delta.paused);
        self.header["limit"] = json!(delta.limit);
        self.patch_tasks(delta.tasks, next, size)
    }

    fn patch_tasks(
        &mut self,
        mut delta: Vec<(usize, Task)>,
        generation: String,
        size: usize,
    ) -> Answer<bool> {
        // Tasks form the first contiguous collection. Validate all positions
        // and serialize replacements before changing the cached generation.
        let old_count = self.rows.partition_point(|r| r.path == "/tasks");
        delta.sort_unstable_by_key(|(i, _)| *i);
        let mut edits = Vec::new();
        let mut appended = Vec::new();
        let mut changed = Vec::with_capacity(delta.len());
        let mut refresh_summary = false;
        let mut resize = false;
        let mut scratch = Vec::new();
        for (i, task) in delta {
            if task.id.trim().is_empty()
                || changed.last() == Some(&i)
                || i > old_count + appended.len()
            {
                return Ok(false);
            }
            if i < old_count {
                let old = &self.rows[i];
                let Payload::Task(prior) = &old.payload else {
                    return Ok(false);
                };
                if prior.id != task.id {
                    return Ok(false);
                }
                refresh_summary |= (prior.status == "done") != (task.status == "done")
                    || prior.dependencies != task.dependencies;
                let row = Row::task(task, &mut scratch)?;
                resize |= old.cost != row.cost;
                edits.push((i, row));
            } else {
                appended.push(Row::task(task, &mut scratch)?);
            }
            changed.push(i);
        }
        if !appended.is_empty() {
            let mut ids = std::collections::HashSet::new();
            for row in self.rows[..old_count].iter().chain(&appended) {
                if !ids.insert(row.id()) {
                    return Ok(false);
                }
            }
        }
        for (i, row) in edits {
            self.rows[i] = row;
        }
        if !appended.is_empty() {
            refresh_summary = true;
            resize = true;
            self.rows.splice(old_count..old_count, appended);
        }
        if resize {
            self.offsets = Self::offsets(&self.rows, size);
        }
        if let Some(windows) = self.windows.get_mut() {
            windows.tasks_changed(&self.rows, old_count, &changed, refresh_summary);
        }
        self.generation = generation;
        Ok(true)
    }

    fn offsets(rows: &[Row], size: usize) -> Vec<usize> {
        let mut offsets = vec![0];
        let mut bytes = 0;
        for (i, row) in rows.iter().enumerate() {
            if i - offsets.last().unwrap() >= size || bytes + row.cost > PAGE_BYTES {
                offsets.push(i);
                bytes = 0;
            }
            bytes += row.cost;
        }
        offsets
    }

    fn prepare_owner_view(state: &mut Company) {
        state.history.clear();
        state.context_notes.clear();
        state.data.events.clear();
        state.mask_knowledge_view();
    }

    fn owner_header(state: &Company, time: i64) -> Answer {
        let mut data = state.view()?;
        data["spend"] = state.ledger.view(time);
        Ok(data)
    }

    fn build(
        mut header: Value,
        tasks: Vec<Task>,
        runs: Vec<Run>,
        messages: Vec<Message>,
        generation: String,
        size: usize,
    ) -> Answer<Self> {
        let mut rows = Vec::with_capacity(tasks.len() + runs.len() + messages.len());
        let mut scratch = Vec::new();
        for task in tasks {
            rows.push(Row::task(task, &mut scratch)?);
        }
        // Indexed history has no attempt rows. Keep canonical collection order.
        for run in runs {
            rows.push(Row::typed("/runs", run, &mut scratch, Payload::Run)?);
        }
        for message in messages {
            rows.push(Row::typed(
                "/messages",
                message,
                &mut scratch,
                Payload::Message,
            )?);
        }
        for &path in COLLECTIONS {
            let Some(field) = header.pointer_mut(path) else {
                if path == "/spend/roles" {
                    continue;
                }
                return Err("invalid snapshot collection".into());
            };
            match field {
                Value::Array(items) if path == "/tasks" && !items.is_empty() => {
                    return Err("invalid snapshot collection".into());
                }
                Value::Array(items) => {
                    for value in std::mem::take(items) {
                        rows.push(Row::new(path, None, value)?);
                    }
                }
                Value::Object(items) => {
                    for (key, value) in std::mem::take(items) {
                        rows.push(Row::new(path, Some(key), value)?);
                    }
                }
                _ => return Err("invalid snapshot collection".into()),
            }
        }
        let offsets = Self::offsets(&rows, size);
        Ok(Self {
            selection: None,
            windows: Default::default(),
            header,
            generation,
            rows,
            offsets,
        })
    }

    fn page(
        &self,
        workspace: &str,
        version: i64,
        size: usize,
        index: usize,
        unchanged: bool,
    ) -> Answer {
        let start = *self.offsets.get(index).ok_or("invalid cursor")?;
        let end = self.offsets.get(index + 1);
        let mut result = self.header.clone();
        let limit = if unchanged {
            start
        } else {
            end.copied().unwrap_or(self.rows.len())
        };
        Self::append(&mut result, &self.rows[start..limit])?;
        result["page"] = json!({"token":self.generation,"unchanged":unchanged,"workspace":workspace,"version":version.to_string(),
            "index":index,"size":size,"count":self.offsets.len(),
            "next":end.map(|_| format!("{}.{}",self.generation,index+1))});
        Ok(result)
    }
    fn append<'a>(result: &mut Value, rows: impl IntoIterator<Item = &'a Row>) -> Answer<()> {
        for row in rows {
            let target = result
                .pointer_mut(row.path)
                .ok_or("invalid snapshot path")?;
            if let Some(key) = &row.key {
                target[key] = row.json().into_owned();
            } else {
                target
                    .as_array_mut()
                    .ok_or("invalid snapshot list")?
                    .push(row.json().into_owned());
            }
        }
        Ok(())
    }
}

impl Desk {
    async fn search_window(
        &self,
        w: &str,
        version: i64,
        snapshot: Arc<Projection>,
        args: &Args,
    ) -> Answer {
        let input = args.clone();
        let (snapshot, input, plan, keys) = tokio::task::spawn_blocking(move || {
            let plan = snapshot.plan(&input, false)?;
            let keys = snapshot.run_keys(&plan)?;
            Ok::<_, String>((snapshot, input, plan, keys))
        })
        .await
        .map_err(err)??;
        let links = if keys.is_empty() {
            None
        } else {
            Some(self.search_links(w, version, &keys).await?)
        };
        // Byte accounting and copying large drafts stay off the async worker.
        tokio::task::spawn_blocking(move || {
            let mut evidence = Vec::new();
            if let Some(links) = links {
                for attempt in links.attempts {
                    evidence.push(Row::new("/attempts", None, json!(attempt))?);
                }
                for (key, transmission) in links.transmissions {
                    evidence.push(Row::new("/transmissions", Some(key), transmission)?);
                }
            }
            snapshot.render(&input, plan, &evidence)
        })
        .await
        .map_err(err)?
    }

    pub(super) async fn snapshot_page(&self, w: &str, args: &Args) -> Answer {
        let window = args.contains_key("view");
        if window && (args.contains_key("cursor") || args.contains_key("page_size"))
            || !window
                && ["query", "offset", "record", "part"]
                    .iter()
                    .any(|key| args.contains_key(*key))
        {
            return Err("invalid snapshot fields".into());
        }
        let size = if window {
            100
        } else {
            required(args, "page_size")?
                .parse::<usize>()
                .ok()
                .filter(|s| (1..=100).contains(s))
                .ok_or("invalid page size")?
        };
        let time = (self.clock)();
        let month = chrono::DateTime::from_timestamp(time, 0)
            .ok_or("invalid time")?
            .format("%Y-%m")
            .to_string();
        let version = self.snapshot_version(w).await?;
        let generation = format!("{w}.{version}.{month}.{size}");
        let unchanged = args.get("known") == Some(&generation);
        if window
            && (args.contains_key("part")
                || !is_overview(get(args, "view")) && args.contains_key("known"))
            && !unchanged
        {
            return Err("stale version".into());
        }
        if args.contains_key("known") && args.contains_key("cursor") {
            return Err("invalid cursor".into());
        }
        let index = if let Some(cursor) = args.get("cursor") {
            let (prefix, n) = cursor.rsplit_once('.').ok_or("invalid cursor")?;
            if prefix != generation {
                return Err("stale version".into());
            }
            n.parse::<u32>()
                .ok()
                .filter(|n| *n > 0)
                .ok_or("invalid cursor")? as usize
        } else {
            0
        };
        let requested = selection(args, unchanged);
        let mut cache = self.pages.lock().await;
        // A live reader owns its previous generation until it finishes. Only
        // move the cached allocation to a worker under exclusive ownership.
        if let Some((from, global)) = cache.as_mut().and_then(Arc::get_mut).and_then(|p| {
            p.delta_base(w, &month, size, version)
                .map(|from| (from, p.selection == Some(Selection::Search)))
        }) {
            let mut delta = self.task_delta(w, from, version).await?;
            if delta.is_none() && global && requested.is_some() {
                delta = self.search_delta(w, from, version, &month).await?;
            }
            if let Some(delta) = delta {
                let mut snapshot = cache.take().ok_or("invalid snapshot")?;
                let next = generation.clone();
                *cache = tokio::task::spawn_blocking(move || -> Answer<Option<Arc<Projection>>> {
                    let projection = Arc::get_mut(&mut snapshot).ok_or("invalid snapshot")?;
                    Ok(projection
                        .apply_delta(delta, next, size, time)?
                        .then_some(snapshot))
                })
                .await
                .map_err(err)??;
            }
        }
        let snapshot = if let Some(p) = cache.as_ref().filter(|p| {
            p.generation == generation
                && (p.selection.is_none()
                    || p.selection == requested
                    || (unchanged
                        && get(args, "view") == "dashboard_alerts"
                        && matches!(p.selection, Some(Selection::Dashboard { alerts: true })))
                    || matches!(
                        (&p.selection, &requested),
                        (Some(Selection::Search), Some(Selection::RunSearch))
                            | (
                                Some(
                                    Selection::Search | Selection::Inbox | Selection::HandoffSearch
                                ),
                                Some(Selection::Handoffs(_) | Selection::HandoffSearch)
                            )
                    ))
        }) {
            Arc::clone(p)
        } else {
            // Polling Today and opening individual reviews should not evict
            // the index under an active search. Keep only one cached projection.
            let keep_projection = cache.as_ref().is_some_and(|p| {
                p.generation == generation
                    && ((p.selection.as_ref().is_some_and(Selection::is_index)
                        && requested.as_ref().is_some_and(|s| !s.is_index()))
                        || (matches!(p.selection, Some(Selection::Dashboard { .. }))
                            && matches!(requested, Some(Selection::Handoffs(_)))))
            });
            let limited = match requested.as_ref() {
                Some(view) => self.load_window(w, version, &month, view).await?,
                None => None,
            };
            let (mut state, tasks, summary) =
                if let Some(WindowData { mut state, summary }) = limited {
                    let tasks = std::mem::take(&mut state.data.tasks);
                    (state, tasks, Some(summary))
                } else {
                    let (state, v, tasks) = self
                        .load_for_projection(w)
                        .await?
                        .ok_or("workspace not found")?;
                    if v != version {
                        return Err("stale version".into());
                    }
                    (state, tasks, None)
                };
            let projection = Arc::new(
                tokio::task::spawn_blocking(move || {
                    Projection::prepare_owner_view(&mut state);
                    // Only take unmodified data fields after applying the normal
                    // owner masking rules. Inline and complete snapshots keep
                    // their full relationships and transport layout.
                    let (runs, messages) = if summary.is_some()
                        && matches!(
                            requested,
                            Some(
                                Selection::Search | Selection::RunSearch | Selection::HandoffSearch
                            )
                        ) {
                        (
                            std::mem::take(&mut state.data.runs),
                            std::mem::take(&mut state.data.messages),
                        )
                    } else {
                        (vec![], vec![])
                    };
                    let data = Projection::owner_header(&state, time)?;
                    let mut view =
                        Projection::build(data, tasks, runs, messages, generation, size)?;
                    if let Some(summary) = summary {
                        view.selection = requested;
                        view.initialize_window(summary);
                    }
                    Ok::<_, String>(view)
                })
                .await
                .map_err(err)??,
            );
            if !keep_projection {
                *cache = Some(Arc::clone(&projection));
            }
            projection
        };
        drop(cache);
        let mut page = if snapshot.selection.as_ref().is_some_and(Selection::is_index) {
            self.search_window(w, version, snapshot, args).await?
        } else if window {
            let input = args.clone();
            tokio::task::spawn_blocking(move || snapshot.window(&input, unchanged))
                .await
                .map_err(err)??
        } else {
            snapshot.page(w, version, size, index, unchanged)?
        };
        // The rolling retained history can expire independently of writes.
        if index == 0 && (!window || is_overview(get(args, "view")) && !args.contains_key("part")) {
            page["events"] = self
                .activity_rows(w, version.saturating_add(1), 250)
                .await?;
        } else if window && get(args, "view") == "settings" && !args.contains_key("part") {
            page["events"] = self.activity_rows(w, version.saturating_add(1), 1).await?;
        }
        if window && self.snapshot_version(w).await? != version {
            return Err("stale version".into());
        }
        Ok(page)
    }
}
