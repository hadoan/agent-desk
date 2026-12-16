//! One redacted owner projection per local Desk. The SQLite generation is
//! checked on every request, including requests made by a different broker.
mod index;
mod windows;
use super::*;
use std::sync::Arc;
use tokio::sync::Mutex;

pub(super) type Cache = Arc<Mutex<Option<Arc<Projection>>>>;
pub(super) struct Projection {
    generation: String,
    windows: std::sync::OnceLock<windows::Windows>,
    header: Value,
    rows: Vec<Row>,
    offsets: Vec<usize>,
}
struct Row {
    cost: usize,
    path: &'static str,
    key: Option<String>,
    value: Value,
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
    fn build(mut header: Value, generation: String, size: usize) -> Answer<Self> {
        let mut rows = vec![];
        let mut offsets = vec![0];
        let mut bytes = 0;
        for &path in COLLECTIONS {
            let Some(field) = header.pointer_mut(path) else {
                if path == "/spend/roles" {
                    continue;
                }
                return Err("invalid snapshot collection".into());
            };
            let mut add = |key: Option<String>, value: Value| -> Answer<()> {
                // Leave headroom for the header, event window and broker envelope.
                let cost = serde_json::to_vec(&value).map_err(err)?.len()
                    + key.as_ref().map_or(0, |k| 6 * k.len())
                    + 8;
                if cost > 8 * 1024 * 1024 {
                    return Err("invalid snapshot record size".into());
                }
                if rows.len() - offsets.last().unwrap() >= size || bytes + cost > 8 * 1024 * 1024 {
                    offsets.push(rows.len());
                    bytes = 0;
                }
                bytes += cost;
                rows.push(Row {
                    cost,
                    path,
                    key,
                    value,
                });
                Ok(())
            };
            match field {
                Value::Array(items) => {
                    for value in std::mem::take(items) {
                        add(None, value)?;
                    }
                }
                Value::Object(items) => {
                    for (key, value) in std::mem::take(items) {
                        add(Some(key), value)?;
                    }
                }
                _ => return Err("invalid snapshot collection".into()),
            }
        }
        Ok(Self {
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
                target[key] = row.value.clone();
            } else {
                target
                    .as_array_mut()
                    .ok_or("invalid snapshot list")?
                    .push(row.value.clone());
            }
        }
        Ok(())
    }
}

impl Desk {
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
                || get(args, "view") != "overview" && args.contains_key("known"))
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
        let mut cache = self.pages.lock().await;
        if cache.as_ref().is_none_or(|p| p.generation != generation) {
            let (mut state, v) = self.load(w).await?.ok_or("workspace not found")?;
            if v != version {
                return Err("stale version".into());
            }
            *cache = Some(Arc::new(
                tokio::task::spawn_blocking(move || {
                    state.history.clear();
                    state.context_notes.clear();
                    state.data.events.clear();
                    state.mask_knowledge_view();
                    let mut data = state.view()?;
                    data["spend"] = state.ledger.view(time);
                    Projection::build(data, generation, size)
                })
                .await
                .map_err(err)??,
            ));
        }
        let snapshot = cache.clone().ok_or("invalid snapshot")?;
        drop(cache);
        let mut page = if window {
            let input = args.clone();
            tokio::task::spawn_blocking(move || snapshot.window(&input, unchanged))
                .await
                .map_err(err)??
        } else {
            snapshot.page(w, version, size, index, unchanged)?
        };
        // The rolling retained history can expire independently of writes.
        if index == 0 && (!window || get(args, "view") == "overview" && !args.contains_key("part"))
        {
            page["events"] = self
                .activity_rows(w, version.saturating_add(1), 250)
                .await?;
        }
        if window && self.snapshot_version(w).await? != version {
            return Err("stale version".into());
        }
        Ok(page)
    }
}
