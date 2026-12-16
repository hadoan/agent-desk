//! Ordered records and key-addressed maps in a single workspace transaction.
//! The header contains null placeholders that cannot decode as a legacy Company.
use super::*;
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
    "/ledger/roles",
    "/ledger/entries",
];
const INVALID: &str = "storage or format error";
fn name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or_default()
}
type Counts = BTreeMap<String, usize>;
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

pub(super) async fn read(
    db: &mut SqliteConnection,
    w: &str,
    body: &str,
    counts: &str,
) -> Answer<(Company, BTreeMap<String, String>)> {
    let mut hashes = BTreeMap::new();
    let mut root: Value = serde_json::from_str(body).map_err(err)?;
    let mut counts: Counts = serde_json::from_str(counts).map_err(err)?;
    // Aggregate already encoded values in storage order, preserving integer
    // precision and avoiding a separate async boundary per row.
    let rows: Vec<(String, i64, i64, String)> = sqlx::query_as(
        "SELECT kind,count(*),max(position),group_concat(payload,',') FROM
        (SELECT kind,position,payload FROM workspace_records WHERE slug=? ORDER BY kind,position)
        GROUP BY kind",
    )
    .bind(w)
    .fetch_all(&mut *db)
    .await
    .map_err(err)?;
    let mut arrays = BTreeMap::new();
    for (kind, n, last, data) in rows {
        if last != n - 1 {
            return Err(INVALID.into());
        }
        arrays.insert(kind, data);
    }
    let fields:Vec<(String,String)>=sqlx::query_as(
        "SELECT kind,group_concat(json_quote(field)||':'||payload,',') FROM workspace_fields WHERE slug=? GROUP BY kind")
        .bind(w).fetch_all(&mut *db).await.map_err(err)?;
    let mut fields = fields.into_iter().collect::<BTreeMap<_, _>>();
    for &path in ARRAYS.iter().chain(MAPS) {
        let kind = name(path);
        let slot = root.pointer_mut(path).ok_or(INVALID)?;
        if !slot.is_null() {
            return Err(INVALID.into());
        }
        let is_list = ARRAYS.contains(&path);
        let raw = if is_list {
            format!("[{}]", arrays.remove(kind).unwrap_or_default())
        } else {
            format!("{{{}}}", fields.remove(kind).unwrap_or_default())
        };
        hashes.insert(kind.to_owned(), digest(&raw));
        let (value, n) = if is_list {
            let rows: Vec<Value> = serde_json::from_str(&raw).map_err(err)?;
            let n = rows.len();
            (Value::Array(rows), n)
        } else {
            let map: serde_json::Map<String, Value> = serde_json::from_str(&raw).map_err(err)?;
            let n = map.len();
            (Value::Object(map), n)
        };
        if counts.remove(kind) != Some(n) {
            return Err(INVALID.into());
        }
        *slot = value;
    }
    if !counts.is_empty() || !arrays.is_empty() || !fields.is_empty() {
        return Err(INVALID.into());
    }
    Ok((serde_json::from_value(root).map_err(err)?, hashes))
}
