mod migrations;
mod publishers;
mod records;
mod task;
use super::*;
pub(crate) use records::lifecycle::{RunRead, RunVersion};
pub(crate) use records::window::{WindowData, WindowSummary};
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode};
use std::sync::{Arc, Mutex};

// One bounded hint per Desk. A cache miss or concurrent read can only
// cause extra comparisons. The durable SQL version still fences the write.
pub(crate) type BasisCache = Arc<Mutex<Option<Arc<Basis>>>>;
pub(crate) struct Basis {
    slug: String,
    version: i64,
    hashes: BTreeMap<String, String>,
}

pub(crate) struct ProjectionDelta {
    pub tasks: Vec<(usize, Task)>,
    pub messages: Vec<(usize, Message)>,
    pub message_count: usize,
    pub paused: bool,
    pub limit: u32,
    pub search: Option<Box<SearchRefresh>>,
}

// Only normalized global search has all three primary collections and
// resolves its run evidence separately. Re-read everything else in scope.
pub(crate) struct SearchRefresh {
    pub state: Company,
    pub runs: Vec<(usize, Run)>,
    pub run_count: usize,
    pub task_count: usize,
    pub open: usize,
}

// Read the latest payload for each changed position. Use the revision index
// even for very deep histories where ordering by position could favor a scan.
async fn changes<T: serde::de::DeserializeOwned>(
    db: &mut sqlx::SqliteConnection,
    w: &str,
    kind: &str,
    from: i64,
    id: fn(&T) -> &str,
) -> Answer<Vec<(usize, T)>> {
    let rows: Vec<(i64, String, String)> = sqlx::query_as(
        "SELECT position,record_id,payload FROM workspace_records INDEXED BY record_changes
         WHERE slug=? AND kind=? AND revision>? ORDER BY position",
    )
    .bind(w)
    .bind(kind)
    .bind(from)
    .fetch_all(db)
    .await
    .map_err(err)?;
    rows.into_iter()
        .map(|(position, key, raw)| {
            let record = serde_json::from_str(&raw).map_err(err)?;
            if id(&record) != key {
                return Err("storage or format error".into());
            }
            Ok((usize::try_from(position).map_err(err)?, record))
        })
        .collect()
}

impl Desk {
    pub(crate) async fn drain(&self) -> Answer<()> {
        let mut tx = self.pool.begin().await.map_err(err)?;
        sqlx::query("INSERT OR IGNORE INTO activity SELECT a.correlation,a.slug,a.version,a.action,a.actor,a.at
             FROM (SELECT * FROM audit WHERE delivered=0 ORDER BY rowid LIMIT 100) a
             JOIN activity_window w ON w.slug=a.slug
             WHERE a.at>?-86400*w.days AND a.version>w.floor_version")
            .bind((self.clock)()).execute(&mut *tx).await.map_err(err)?;
        // The retention trigger can discard a retired row immediately after
        // projection. Acknowledge the exact ordered batch even in that case.
        sqlx::query("UPDATE audit SET delivered=1 WHERE rowid IN (SELECT rowid FROM audit WHERE delivered=0 ORDER BY rowid LIMIT 100)")
            .execute(&mut *tx).await.map_err(err)?;
        tx.commit().await.map_err(err)
    }
    pub(crate) async fn history(&self, w: &str, before: i64) -> Answer {
        self.drain().await?;
        sqlx::query("DELETE FROM activity WHERE slug=? AND at<=?-(SELECT 86400*days FROM activity_limits WHERE slug=?)")
            .bind(w).bind((self.clock)()).bind(w).execute(&self.pool).await.map_err(err)?;
        self.activity_rows(w, before, 100).await
    }
    pub async fn at(root: PathBuf, clock: fn() -> i64) -> Answer<Self> {
        if !root.is_absolute() {
            return Err("absolute data root required".into());
        }
        tokio::fs::create_dir_all(&root).await.map_err(err)?;
        let pool = SqlitePool::connect_with(
            SqliteConnectOptions::new()
                .filename(root.join("desk.sqlite"))
                .foreign_keys(true)
                .journal_mode(SqliteJournalMode::Wal)
                .create_if_missing(true),
        )
        .await
        .map_err(err)?;
        migrations::run(&pool).await.map_err(err)?;
        let startup_cleanup = Self::cleanup_native(&root).await;
        Ok(Self {
            pool,
            root,
            clock,
            startup_cleanup,
            pages: Default::default(),
            basis: Default::default(),
            selection_seen: Default::default(),
            browser: Default::default(),
        })
    }
    pub(crate) async fn selection_version(&self, w: &str) -> Answer<Option<i64>> {
        sqlx::query_scalar(
            "SELECT version FROM spaces WHERE slug=? AND (json_type(snapshot,'$.autonomy')='object' OR json_type(snapshot,'$.harness')='object') AND json_extract(snapshot,'$.data.paused')=0"
        ).bind(w).fetch_optional(&self.pool).await.map_err(err)
    }
    pub(crate) async fn cleanup_native(root: &std::path::Path) -> Value {
        #[cfg(windows)]
        {
            let path = root.to_path_buf();
            tokio::task::spawn_blocking(move || json!(adapters::recover_native(&path)))
                .await
                .unwrap_or_else(|_| json!({"pending":1}))
        }
        #[cfg(not(windows))]
        {
            let _ = root;
            Value::Null
        }
    }
    pub(crate) async fn spaces(&self) -> Answer<Vec<String>> {
        sqlx::query_scalar("SELECT slug FROM spaces ORDER BY slug")
            .fetch_all(&self.pool)
            .await
            .map_err(err)
    }
    pub(crate) async fn integrity(&self) -> Answer<String> {
        sqlx::query_scalar("PRAGMA quick_check")
            .fetch_one(&self.pool)
            .await
            .map_err(err)
    }
    pub(crate) async fn snapshot_version(&self, workspace: &str) -> Answer<i64> {
        sqlx::query_scalar("SELECT version FROM spaces WHERE slug=?")
            .bind(workspace)
            .fetch_optional(&self.pool)
            .await
            .map_err(err)?
            .ok_or_else(|| "workspace not found".into())
    }
    pub(crate) async fn load(&self, w: &str) -> Answer<Option<(Company, i64)>> {
        self.hydrate(w, true).await
    }

    // The owner projection consumes tasks directly and will never save this
    // state, so it needs neither a second task tree nor a digest for each list.
    pub(crate) async fn load_for_projection(
        &self,
        w: &str,
    ) -> Answer<Option<(Company, i64, Vec<Task>)>> {
        Ok(self.hydrate(w, false).await?.map(|(mut state, version)| {
            let tasks = std::mem::take(&mut state.data.tasks);
            (state, version, tasks)
        }))
    }

    async fn hydrate(&self, w: &str, for_update: bool) -> Answer<Option<(Company, i64)>> {
        let mut tx = self.pool.begin().await.map_err(err)?;
        let record:Option<(String,i64,Option<String>)>=sqlx::query_as(
            "SELECT s.snapshot,s.version,l.counts FROM spaces s LEFT JOIN workspace_layout l ON s.slug=l.slug WHERE s.slug=?")
            .bind(w).fetch_optional(&mut *tx).await.map_err(err)?;
        let Some((body, v, counts)) = record else {
            return Ok(None);
        };
        let mut state: Company = if let Some(counts) = counts {
            let mut hashes = for_update.then(BTreeMap::new);
            let state = records::read(&mut tx, w, &body, &counts, hashes.as_mut()).await?;
            if let Some(hashes) = hashes
                && let Ok(mut cache) = self.basis.lock()
            {
                *cache = Some(Arc::new(Basis {
                    slug: w.to_owned(),
                    version: v,
                    hashes,
                }));
            }
            state
        } else {
            serde_json::from_str(&body).map_err(err)?
        };
        tx.commit().await.map_err(err)?;
        state.bind_workspace(w)?;
        state.handbook = self.handbook(w);
        Ok(Some((state, v)))
    }
    async fn audit(
        db: &mut sqlx::SqliteConnection,
        w: &str,
        v: i64,
        actor: &str,
        action: &str,
        time: i64,
    ) -> Answer<()> {
        sqlx::query("INSERT INTO audit VALUES(?,?,?,?,?,?,0)")
            .bind(uid())
            .bind(w)
            .bind(actor)
            .bind(action)
            .bind(time)
            .bind(v + 1)
            .execute(db)
            .await
            .map_err(err)?;
        Ok(())
    }
    fn settle(state: &mut Company, time: i64) -> Answer<()> {
        state.settle_workflows(time);
        state.settle_stopped_attempts(time)
    }

    pub(crate) async fn save(
        &self,
        w: &str,
        v: i64,
        state: &mut Company,
        action: &str,
        actor: &str,
        time: i64,
    ) -> Answer<()> {
        Self::settle(state, time)?;
        // Display events come from the retained audit window on read. Do not
        // duplicate stale event copies in new workspace snapshots or backups.
        state.data.events.clear();
        let basis = self
            .basis
            .lock()
            .ok()
            .and_then(|b| b.clone())
            .filter(|b| b.slug == w && b.version == v);
        let (body, parts) = records::split(state, basis.as_deref())?;
        let mut packages = Vec::new();
        for package in &state.pending_packages {
            package.validate()?;
            packages.push((&package.digest, serde_json::to_vec(package).map_err(err)?));
        }
        let mut tx = self.pool.begin().await.map_err(err)?;
        let changed = if v == 0 {
            sqlx::query("INSERT OR IGNORE INTO spaces VALUES(?,1,?)")
                .bind(w)
                .bind(body)
                .execute(&mut *tx)
                .await
        } else {
            sqlx::query("UPDATE spaces SET version=version+1,snapshot=? WHERE slug=? AND version=?")
                .bind(body)
                .bind(w)
                .bind(v)
                .execute(&mut *tx)
                .await
        }
        .map_err(err)?;
        if changed.rows_affected() != 1 {
            return Err("version conflict, refresh and retry".into());
        }
        for (hash, data) in packages {
            sqlx::query("INSERT OR IGNORE INTO skill_packages VALUES(?,?,?)")
                .bind(w)
                .bind(hash)
                .bind(data)
                .execute(&mut *tx)
                .await
                .map_err(err)?;
        }
        records::write(&mut tx, w, v + 1, parts).await?;
        Self::audit(&mut tx, w, v, actor, action, time).await?;
        tx.commit().await.map_err(err)
    }
    pub(crate) async fn package(&self, w: &str, hash: &str) -> Answer<adapters::skills::Package> {
        let bytes: Vec<u8> =
            sqlx::query_scalar("SELECT payload FROM skill_packages WHERE slug=? AND digest=?")
                .bind(w)
                .bind(hash)
                .fetch_one(&self.pool)
                .await
                .map_err(err)?;
        let package: adapters::skills::Package = serde_json::from_slice(&bytes).map_err(err)?;
        package.validate()?;
        if package.digest != hash {
            return Err("skill archive mismatch".into());
        }
        Ok(package)
    }
    pub(crate) async fn backup(&self, w: &str, s: &Company) -> Answer {
        let id = uid();
        let path = self.root.join(format!("{w}-{id}.local"));
        let mut packages = vec![];
        for hash in s.manifests.keys() {
            packages.push(self.package(w, hash).await?)
        }
        // Only make an extra copy for older workspaces containing fields
        // that would now be rejected at entry or stale embedded events.
        let mut copy;
        let (snapshot, privacy) = if s.needs_knowledge_mask() || !s.data.events.is_empty() {
            copy = serde_json::from_slice::<Company>(&serde_json::to_vec(s).map_err(err)?)
                .map_err(err)?;
            copy.mask_knowledge_view();
            copy.data.events.clear();
            (
                &copy,
                "Private plaintext, keep on this device. Legacy activity or sensitive memory and check fields omitted.",
            )
        } else {
            (s, "Private plaintext, keep on this device")
        };
        let data = serde_json::to_vec(&(2, w, snapshot, packages)).map_err(err)?;
        tokio::fs::write(&path, &data).await.map_err(err)?;
        Ok(json!({"path":path,"id":id,"privacy":privacy}))
    }
    pub(crate) async fn restore(&self, w: &str, id: &str, time: i64) -> Answer<Company> {
        let id = uuid::Uuid::parse_str(id).map_err(err)?;
        let bytes = tokio::fs::read(self.root.join(format!("{w}-{id}.local")))
            .await
            .map_err(err)?;
        let (schema, key, mut state, packages): (
            u32,
            String,
            Company,
            Vec<adapters::skills::Package>,
        ) = match serde_json::from_slice(&bytes) {
            Ok(data) => data,
            Err(_) => {
                let (version, key, old): (u32, String, Company) =
                    serde_json::from_slice(&bytes).map_err(err)?;
                (version, key, old, vec![])
            }
        };
        if !matches!(schema, 1 | 2)
            || key != w
            || state.workspace != w
            || state.manifests.len() != packages.len()
        {
            return Err("backup mismatch".into());
        }
        state.bind_workspace(w)?;
        let mut seen = std::collections::BTreeSet::new();
        state.validate_draft_history()?;
        for p in packages {
            p.validate()?;
            let saved = state.manifests.get(&p.digest).ok_or("unknown package")?;
            let expected = p.manifest();
            if !seen.insert(p.digest.clone())
                || ["mode", "tools", "name", "files", "digest"]
                    .iter()
                    .any(|key| saved[*key] != expected[*key])
                || state
                    .data
                    .skills
                    .iter()
                    .filter(|s| s.digest == p.digest)
                    .any(|s| s.text != p.text)
            {
                return Err("backup package metadata mismatch".into());
            }
            state.pending_packages.push(p)
        }
        for (id, pin) in &state.snapshot_pins {
            let skill = state.revision(id)?;
            if &skill.digest != pin
                || (!seen.contains(pin) && (!skill.path.is_empty() || digest(&skill.text) != *pin))
            {
                return Err("backup snapshot mismatch".into());
            }
        }
        // Backups roll back slot keys, but the audit log survives both restore
        // and activity clearing. Protect consumed slots even after clock rollback.
        let latest: Option<i64> =
            sqlx::query_scalar("SELECT max(at) FROM audit WHERE slug=? AND actor='scheduler'")
                .bind(w)
                .fetch_one(&self.pool)
                .await
                .map_err(err)?;
        state.freeze(time.max(latest.unwrap_or(time)))?;
        Ok(state)
    }
}
