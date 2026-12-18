//! Ordered records and key-addressed maps in a single workspace transaction.
//! The header contains null placeholders that cannot decode as a legacy Company.
pub(crate) mod lifecycle;
pub(crate) mod window;
use super::*;
use sha2::{Digest, Sha256};
use sqlx::{QueryBuilder, Sqlite, SqliteConnection};

const ARRAYS: &[&str] = &[
    "/data/tasks",
    "/data/agents",
    "/data/runs",
    "/data/messages",
    "/data/notes",
    "/data/skills",
    "/data/schedules",
    "/board/flows",
    "/board/posts",
    "/history",
    "/attempts",
    "/skill_checks",
    "/engineering/tickets",
    "/policy/restrictions",
    "/scheduled",
];
const MAPS: &[&str] = &[
    "/review_dates",
    "/retention",
    "/note_versions",
    "/context_notes",
    "/tool_receipts",
    "/local_slots",
    "/connections",
    "/transmissions",
    "/manifests",
    "/bindings",
    "/reviewed_skills",
    "/snapshot_pins",
    "/keys",
    "/leases",
    "/due",
    "/pins",
    "/grants",
    "/deciders",
    "/draft_history",
    "/handoffs",
    "/ledger/roles",
    "/ledger/entries",
];
const INVALID: &str = "storage or format error";
fn name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or_default()
}
type Counts = BTreeMap<String, usize>;
// Early schema 12 manifests have neither a placeholder nor a count.
// Only this exact pair is optional. Unexpected rows still fail validation.
fn legacy_maps(root: &mut Value, counts: &mut Counts) {
    for key in ["draft_history", "handoffs"] {
        if root.get(key).is_none() && !counts.contains_key(key) {
            root[key] = Value::Null;
            counts.insert(key.into(), 0);
        }
    }
}
// The manifest and the selected records must describe the same transaction.
// record_changes covers the position (part of the WITHOUT ROWID primary key).
// With unique nonnegative positions, count and maximum detect any gaps.
async fn validate(
    db: &mut SqliteConnection,
    w: &str,
    body: &str,
    counts: &str,
) -> Answer<(Value, usize, usize, usize)> {
    let mut root: Value = serde_json::from_str(body).map_err(err)?;
    let mut expected: Counts = serde_json::from_str(counts).map_err(err)?;
    legacy_maps(&mut root, &mut expected);
    let tasks = *expected.get("tasks").ok_or(INVALID)?;
    let messages = *expected.get("messages").ok_or(INVALID)?;
    let runs = *expected.get("runs").ok_or(INVALID)?;
    let groups: Vec<(String, i64, i64)> = sqlx::query_as(
        "SELECT kind,count(*),max(position) FROM workspace_records INDEXED BY record_changes
         WHERE slug=? GROUP BY kind",
    )
    .bind(w)
    .fetch_all(&mut *db)
    .await
    .map_err(err)?;
    let mut lists = Counts::new();
    for (kind, n, last) in groups {
        if n - 1 != last {
            return Err(INVALID.into());
        }
        lists.insert(kind, n as usize);
    }
    let groups: Vec<(String, i64)> = sqlx::query_as(
        "SELECT kind,count(*) FROM workspace_fields INDEXED BY field_counts WHERE slug=? GROUP BY kind")
        .bind(w).fetch_all(&mut *db).await.map_err(err)?;
    let mut maps: Counts = groups.into_iter().map(|(k, n)| (k, n as usize)).collect();
    for (paths, actual, empty) in [
        (ARRAYS, &mut lists, json!([])),
        (MAPS, &mut maps, json!({})),
    ] {
        for &path in paths {
            let slot = root.pointer_mut(path).ok_or(INVALID)?;
            let key = name(path);
            if !slot.is_null()
                || expected.remove(key) != Some(actual.remove(key).unwrap_or_default())
            {
                return Err(INVALID.into());
            }
            *slot = empty.clone();
        }
    }
    if !expected.is_empty() || !lists.is_empty() || !maps.is_empty() {
        return Err(INVALID.into());
    }
    Ok((root, tasks, runs, messages))
}

pub(super) struct Parts {
    values: BTreeMap<&'static str, Value>,
    counts: String,
    task_safe: bool,
    idle: bool,
    paused: bool,
}

pub(super) fn split(state: &Company, basis: Option<&Basis>) -> Answer<(String, Option<Parts>)> {
    let mut root = serde_json::to_value(state).map_err(err)?;
    let records = ARRAYS
        .iter()
        .filter_map(|path| root.pointer(path)?.as_array())
        .map(Vec::len)
        .sum::<usize>();
    if records < 128 {
        let body = serde_json::to_string(&root).map_err(err)?;
        if body.len() < 256 * 1024 {
            return Ok((body, None));
        }
    }
    let mut counts = Counts::new();
    let mut values = BTreeMap::new();
    for &path in ARRAYS.iter().chain(MAPS) {
        // Keep the existing layout for workspaces that have never used the queue.
        if path == "/handoffs" && state.handoffs.is_empty() {
            root.as_object_mut().ok_or(INVALID)?.remove("handoffs");
            continue;
        }
        let value = root.pointer_mut(path).ok_or(INVALID)?.take();
        let count = match &value {
            Value::Array(a) if ARRAYS.contains(&path) => a.len(),
            Value::Object(m) if MAPS.contains(&path) => m.len(),
            _ => return Err(INVALID.into()),
        };
        counts.insert(name(path).into(), count);
        // Do this outside the write transaction. An unrelated operation
        // should not send every large collection back through SQLite.
        if let Some(hash) = basis.and_then(|b| b.hashes.get(name(path)))
            && *hash == digest(serde_json::to_vec(&value).map_err(err)?)
        {
            continue;
        }
        values.insert(name(path), value);
    }
    let task_safe =
        state.board.flows.is_empty() && state.attempts.iter().all(|a| a.ended.is_some());
    // Conservative: the normal scheduler always handles timed or live work.
    let idle = state.due.is_empty()
        && state.review_dates.is_empty()
        && state.retention.is_empty()
        && !state.data.runs.iter().any(|r| {
            matches!(
                r.status.as_str(),
                "queued" | "running" | "retry_wait" | "supervising"
            )
        });
    Ok((
        serde_json::to_string(&root).map_err(err)?,
        Some(Parts {
            values,
            counts: serde_json::to_string(&counts).map_err(err)?,
            task_safe,
            idle,
            paused: state.data.paused,
        }),
    ))
}

// A general transition may change many collections. Let SQLite compare the
// canonical values and only dirty differing rows. Array positions preserve
// duplicates in history and skill revisions. Map keys have no ordinal.
pub(super) async fn write(
    db: &mut SqliteConnection,
    w: &str,
    version: i64,
    parts: Option<Parts>,
) -> Answer<()> {
    let Some(parts) = parts else {
        sqlx::query("DELETE FROM workspace_layout WHERE slug=?")
            .bind(w)
            .execute(db)
            .await
            .map_err(err)?;
        return Ok(());
    };
    sqlx::query(
        "INSERT INTO workspace_layout VALUES(?,?,?,?,?,?)
        ON CONFLICT(slug) DO UPDATE SET counts=excluded.counts,task_base=excluded.task_base,
        task_safe=excluded.task_safe,idle=excluded.idle,paused=excluded.paused",
    )
    .bind(w)
    .bind(parts.counts)
    .bind(version)
    .bind(parts.task_safe)
    .bind(parts.idle)
    .bind(parts.paused)
    .execute(&mut *db)
    .await
    .map_err(err)?;
    for (kind, items) in parts.values {
        match items {
            Value::Array(items) => {
                sqlx::query(
                    "DELETE FROM workspace_records WHERE slug=? AND kind=? AND position>=?",
                )
                .bind(w)
                .bind(kind)
                .bind(items.len() as i64)
                .execute(&mut *db)
                .await
                .map_err(err)?;
                for (page, chunk) in items.chunks(100).enumerate() {
                    let mut q = QueryBuilder::<Sqlite>::new(
                        "INSERT INTO workspace_records(slug,kind,position,record_id,payload,revision) ",
                    );
                    q.push_values(chunk.iter().enumerate(), |mut b, (i, val)| {
                        b.push_bind(w)
                            .push_bind(kind)
                            .push_bind((page * 100 + i) as i64)
                            .push_bind(val["id"].as_str().unwrap_or_default())
                            .push_bind(val.to_string())
                            .push_bind(version);
                    });
                    q.push(" ON CONFLICT(slug,kind,position) DO UPDATE SET record_id=excluded.record_id,payload=excluded.payload,revision=excluded.revision WHERE payload<>excluded.payload OR record_id<>excluded.record_id");
                    q.build().execute(&mut *db).await.map_err(err)?;
                }
            }
            Value::Object(items) => {
                let keys = items.keys().collect::<Vec<_>>();
                sqlx::query("DELETE FROM workspace_fields WHERE slug=? AND kind=? AND field NOT IN (SELECT value FROM json_each(?))")
                    .bind(w).bind(kind).bind(serde_json::to_string(&keys).map_err(err)?).execute(&mut *db).await.map_err(err)?;
                for chunk in keys.chunks(100) {
                    let mut q = QueryBuilder::<Sqlite>::new(
                        "INSERT INTO workspace_fields(slug,kind,field,payload,revision) ",
                    );
                    q.push_values(chunk, |mut b, k| {
                        b.push_bind(w)
                            .push_bind(kind)
                            .push_bind(*k)
                            .push_bind(items[*k].to_string())
                            .push_bind(version);
                    });
                    q.push(" ON CONFLICT(slug,kind,field) DO UPDATE SET payload=excluded.payload,revision=excluded.revision WHERE payload<>excluded.payload");
                    q.build().execute(&mut *db).await.map_err(err)?;
                }
            }
            _ => return Err(INVALID.into()),
        }
    }
    Ok(())
}

// Use a primary-key seek instead of OFFSET. No single SQL aggregate needs
// to hold a full large collection. A 512-row batch can span several kinds.
const BATCH_SIZE: i64 = 512;

#[derive(sqlx::FromRow)]
struct Batch {
    kind: String,
    n: i64,
    last: i64,
    payloads: String,
}

impl Batch {
    fn append<T: serde::de::DeserializeOwned>(&self, target: &mut Vec<T>) -> Answer<()> {
        if self.last != target.len() as i64 + self.n - 1 {
            return Err(INVALID.into());
        }
        let items: Vec<T> = serde_json::from_str(&format!("[{}]", self.payloads)).map_err(err)?;
        if items.len() as i64 != self.n {
            return Err(INVALID.into());
        }
        target.extend(items);
        Ok(())
    }
}

pub(super) async fn read(
    db: &mut SqliteConnection,
    w: &str,
    body: &str,
    counts: &str,
    mut hashes: Option<&mut BTreeMap<String, String>>,
) -> Answer<Company> {
    let mut root: Value = serde_json::from_str(body).map_err(err)?;
    let mut counts: Counts = serde_json::from_str(counts).map_err(err)?;
    legacy_maps(&mut root, &mut counts);
    for &path in ARRAYS {
        let slot = root.pointer_mut(path).ok_or(INVALID)?;
        if !slot.is_null() {
            return Err(INVALID.into());
        }
        *slot = Value::Array(Vec::new());
    }

    let mut tasks = Vec::<Task>::new();
    let mut digests = BTreeMap::new();
    let mut kind = String::new();
    let mut start = 0;
    loop {
        let batches: Vec<Batch> = sqlx::query_as(
            "SELECT kind,count(*) AS n,max(position) AS last,group_concat(payload,',') AS payloads
             FROM (SELECT kind,position,payload FROM workspace_records
                   WHERE slug=? AND (kind,position)>=(?,?)
                   ORDER BY kind,position LIMIT ?)
             GROUP BY kind ORDER BY kind",
        )
        .bind(w)
        .bind(&kind)
        .bind(start)
        .bind(BATCH_SIZE)
        .fetch_all(&mut *db)
        .await
        .map_err(err)?;
        let mut rows = 0;
        for batch in batches {
            let path = ARRAYS
                .iter()
                .find(|p| name(p) == batch.kind)
                .ok_or(INVALID)?;
            // Decode tasks directly into their domain type. Avoid allocating
            // and then immediately consuming a JSON object for every task.
            if batch.kind == "tasks" {
                batch.append(&mut tasks)?;
            } else {
                let items = root
                    .pointer_mut(path)
                    .and_then(Value::as_array_mut)
                    .ok_or(INVALID)?;
                batch.append(items)?;
            }
            if hashes.is_some() {
                let hash = digests.entry(*path).or_insert_with(Sha256::new);
                hash.update(if batch.kind == kind { b"," } else { b"[" });
                hash.update(&batch.payloads);
            }
            rows += batch.n;
            kind = batch.kind;
            start = batch.last + 1;
        }
        if rows < BATCH_SIZE {
            break;
        }
    }
    for &path in ARRAYS {
        let kind = name(path);
        let n = if kind == "tasks" {
            tasks.len()
        } else {
            root.pointer(path)
                .and_then(Value::as_array)
                .ok_or(INVALID)?
                .len()
        };
        if counts.remove(kind) != Some(n) {
            return Err(INVALID.into());
        }
        if let Some(hashes) = hashes.as_deref_mut() {
            let hash = match digests.remove(path) {
                Some(hash) => format!("{:x}", hash.chain_update(b"]").finalize()),
                None => digest("[]"),
            };
            hashes.insert(kind.to_owned(), hash);
        }
    }

    let fields: Vec<(String, String)> = sqlx::query_as(
        "SELECT kind,group_concat(json_quote(field)||':'||payload,',') FROM
         (SELECT kind,field,payload FROM workspace_fields WHERE slug=? AND (? OR kind<>'draft_history') ORDER BY kind,field)
         GROUP BY kind",
    )
    .bind(w)
    .bind(hashes.is_some())
    .fetch_all(&mut *db)
    .await
    .map_err(err)?;
    let mut fields = fields.into_iter().collect::<BTreeMap<_, _>>();
    for &path in MAPS {
        let kind = name(path);
        let slot = root.pointer_mut(path).ok_or(INVALID)?;
        if !slot.is_null() {
            return Err(INVALID.into());
        }
        if kind == "draft_history" && hashes.is_none() {
            let rows: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM workspace_fields WHERE slug=? AND kind='draft_history'",
            )
            .bind(w)
            .fetch_one(&mut *db)
            .await
            .map_err(err)?;
            if counts.remove(kind) != Some(rows as usize) {
                return Err(INVALID.into());
            }
            *slot = json!({});
            continue;
        }
        let raw = format!("{{{}}}", fields.remove(kind).unwrap_or_default());
        if let Some(hashes) = hashes.as_deref_mut() {
            hashes.insert(kind.to_owned(), digest(&raw));
        }
        let map: serde_json::Map<String, Value> = serde_json::from_str(&raw).map_err(err)?;
        if counts.remove(kind) != Some(map.len()) {
            return Err(INVALID.into());
        }
        *slot = Value::Object(map);
    }
    if !counts.is_empty() || !fields.is_empty() {
        return Err(INVALID.into());
    }
    let mut state: Company = serde_json::from_value(root).map_err(err)?;
    state.data.tasks = tasks;
    Ok(state)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn mixed_batches_preserve_order_counts_and_collection_hashes() -> Answer<()> {
        let root = tempfile::tempdir().unwrap();
        let desk = Desk::at(root.path().to_owned(), || 0).await?;
        let mut state =
            Company::create("cold", &Args::from([("template".into(), "blank".into())]))?;
        // One owner and two lists, each crossing a batch, with an exact final boundary.
        state.data.messages = (0..BATCH_SIZE + 1)
            .map(|i| Message {
                id: format!("m-{i}"),
                ..Default::default()
            })
            .collect();
        state.data.tasks = (0..2 * BATCH_SIZE - 2)
            .map(|i| Task {
                id: format!("t-{i}"),
                title: format!("item {i}, \"quoted\""),
                ..Default::default()
            })
            .collect();
        state.note_versions.insert("k".into(), 42);
        desk.save("cold", 0, &mut state, "init", "owner", 0).await?;

        let (mut projection, v, tasks) = desk.load_for_projection("cold").await?.unwrap();
        assert_eq!(v, 1);
        assert!(projection.data.tasks.is_empty());
        assert!(desk.basis.lock().unwrap().is_none());
        projection.data.tasks = tasks;
        assert_eq!(json!(projection), json!(state));

        let (loaded, _) = desk.load("cold").await?.unwrap();
        assert_eq!(json!(loaded), json!(state));
        let basis = desk.basis.lock().unwrap().clone().unwrap();
        let (_, parts) = split(&loaded, Some(&basis))?;
        assert!(parts.unwrap().values.is_empty());

        // Preserve the total count but introduce a gap in the next batch.
        sqlx::query("UPDATE workspace_records SET position=4096 WHERE slug='cold' AND kind='tasks' AND position=512")
            .execute(&desk.pool).await.map_err(err)?;
        assert!(desk.load_for_projection("cold").await.is_err());
        assert!(desk.load("cold").await.is_err());
        Ok(())
    }
}
