//! One redacted owner projection per local Desk. The SQLite generation is
//! checked on every request, including requests made by a different broker.
use super::*;
use std::sync::Arc;
use tokio::sync::Mutex;

pub(super) type Cache = Arc<Mutex<Option<Projection>>>;
pub(super) struct Projection {
    generation: String,
    header: Value,
    rows: Vec<Row>,
    offsets: Vec<usize>,
}
struct Row {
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
                rows.push(Row { path, key, value });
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
        for row in &self.rows[start..limit] {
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
        result["page"] = json!({"token":self.generation,"unchanged":unchanged,"workspace":workspace,"version":version.to_string(),
            "index":index,"size":size,"count":self.offsets.len(),
            "next":end.map(|_| format!("{}.{}",self.generation,index+1))});
        Ok(result)
    }
}

impl Desk {
    pub(super) async fn snapshot_page(&self, w: &str, args: &Args) -> Answer {
        let size = required(args, "page_size")?
            .parse::<usize>()
            .ok()
            .filter(|s| (1..=100).contains(s))
            .ok_or("invalid page size")?;
        let time = (self.clock)();
        let month = chrono::DateTime::from_timestamp(time, 0)
            .ok_or("invalid time")?
            .format("%Y-%m")
            .to_string();
        let version = self.snapshot_version(w).await?;
        let generation = format!("{w}.{version}.{month}.{size}");
        let unchanged = args.get("known") == Some(&generation);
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
            state.history.clear();
            state.context_notes.clear();
            state.data.events.clear();
            state.mask_knowledge_view();
            let mut data = state.view()?;
            data["spend"] = state.ledger.view(time);
            *cache = Some(Projection::build(data, generation, size)?);
        }
        let mut page = cache
            .as_ref()
            .ok_or("invalid snapshot")?
            .page(w, version, size, index, unchanged)?;
        drop(cache);
        // The rolling retained history can expire independently of writes.
        if index == 0 {
            page["events"] = self
                .activity_rows(w, version.saturating_add(1), 250)
                .await?;
        }
        Ok(page)
    }
}
