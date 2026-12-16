use super::*;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode};
impl Desk {
    pub async fn at(root: PathBuf, clock: fn() -> i64) -> Answer<Self> {
        if !root.is_absolute() {
            return Err("absolute data root required".into());
        }
        tokio::fs::create_dir_all(&root).await.map_err(err)?;
        let pool = SqlitePool::connect_with(
            SqliteConnectOptions::new()
                .filename(root.join("desk.sqlite"))
                .journal_mode(SqliteJournalMode::Wal)
                .create_if_missing(true),
        )
        .await
        .map_err(err)?;
        sqlx::migrate!().run(&pool).await.map_err(err)?;
        Ok(Self { pool, root, clock })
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
    pub(crate) async fn load(&self, w: &str) -> Answer<Option<(Company, i64)>> {
        let r: Option<(String, i64)> =
            sqlx::query_as("SELECT snapshot,version FROM spaces WHERE slug=?")
                .bind(w)
                .fetch_optional(&self.pool)
                .await
                .map_err(err)?;
        r.map(|(s, v)| Ok((serde_json::from_str(&s).map_err(err)?, v)))
            .transpose()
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
        let id = uid();
        let rows = &mut state.data.events;
        rows.insert(
            0,
            EventRow {
                id: id.clone(),
                action: action.into(),
                actor: actor.into(),
                at: time,
            },
        );
        rows.truncate(250);
        let body = serde_json::to_string(state).map_err(err)?;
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
        sqlx::query("INSERT INTO audit VALUES(?,?,?,?,?,?,0)")
            .bind(id)
            .bind(w)
            .bind(actor)
            .bind(action)
            .bind(time)
            .bind(v + 1)
            .execute(&mut *tx)
            .await
            .map_err(err)?;
        tx.commit().await.map_err(err)
    }
    pub(crate) async fn backup(&self, w: &str, s: &Company) -> Answer {
        let id = uid();
        let path = self.root.join(format!("{w}-{id}.local"));
        let data = serde_json::to_vec(&(1, w, s)).map_err(err)?;
        tokio::fs::write(&path, &data).await.map_err(err)?;
        Ok(json!({"path":path,"id":id,"privacy":"Private plaintext, keep on this device"}))
    }
    pub(crate) async fn restore(&self, w: &str, id: &str) -> Answer<Company> {
        let id = uuid::Uuid::parse_str(id).map_err(err)?;
        let bytes = tokio::fs::read(self.root.join(format!("{w}-{id}.local")))
            .await
            .map_err(err)?;
        let (schema, key, state): (u32, String, Company) =
            serde_json::from_slice(&bytes).map_err(err)?;
        if schema != 1 || key != w || state.workspace != w {
            return Err("backup mismatch".into());
        }
        Ok(state)
    }
}
