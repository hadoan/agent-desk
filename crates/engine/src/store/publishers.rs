//! Workspace-local publisher decisions live in the header, separate from
//! immutable skill packages. Changes never trigger workflow settlement.
use super::*;
use contracts::responses::PublisherKeys;

impl Desk {
    pub(crate) async fn publisher_policy(&self, w: &str) -> Answer<(PublisherKeys, i64)> {
        let (raw, version): (Option<String>, i64) = sqlx::query_as(
            "SELECT json_extract(snapshot,'$.publisher_keys'),version FROM spaces
             WHERE slug=? AND json_extract(snapshot,'$.workspace')=slug",
        )
        .bind(w)
        .fetch_optional(&self.pool)
        .await
        .map_err(err)?
        .ok_or("workspace not found")?;
        let keys = raw
            .map(|s| serde_json::from_str(&s).map_err(err))
            .transpose()?
            .unwrap_or_default();
        Ok((keys, version))
    }

    pub(crate) async fn save_publisher_policy(
        &self,
        w: &str,
        version: i64,
        keys: &PublisherKeys,
        action: Action,
    ) -> Answer<()> {
        let mut tx = self.pool.begin().await.map_err(err)?;
        let result = sqlx::query(
            "UPDATE spaces SET version=version+1,snapshot=json_set(snapshot,'$.publisher_keys',json(?))
             WHERE slug=? AND version=?",
        )
        .bind(serde_json::to_string(keys).map_err(err)?)
        .bind(w)
        .bind(version)
        .execute(&mut *tx)
        .await
        .map_err(err)?;
        if result.rows_affected() != 1 {
            return Err("stale version".into());
        }
        Self::audit(&mut tx, w, version, "owner", action.name(), (self.clock)()).await?;
        tx.commit().await.map_err(err)
    }
}
