//! Owner-only controls for the activity display. The source audit and business
//! records are never deleted or imported from a backup by these operations.
use crate::{Answer, Args, Desk, err, memory, required, uid};
use contracts::Action;
use serde_json::json;
use tokio::io::AsyncWriteExt;

const WINDOW: &str =
    "SELECT a.correlation,a.version,coalesce(p.action,a.action),coalesce(p.actor,a.actor),a.at
    FROM audit a JOIN activity_window w ON w.slug=a.slug
    LEFT JOIN activity p ON p.correlation=a.correlation AND p.slug=a.slug
    WHERE a.slug=? AND a.version<=w.version
      AND a.version>w.floor_version AND a.version<? AND a.at>?-86400*w.days
    ORDER BY a.version DESC LIMIT ?";

impl Desk {
    /// Include newly committed rows even while the outbox consumer catches up.
    pub(crate) async fn activity_rows(&self, w: &str, before: i64, limit: i64) -> Answer {
        let rows: Vec<(String, i64, String, String, i64)> = sqlx::query_as(WINDOW)
            .bind(w)
            .bind(before)
            .bind((self.clock)())
            .bind(limit.clamp(1, 5000))
            .fetch_all(&self.pool)
            .await
            .map_err(err)?;
        Ok(json!(
            rows.into_iter()
                .map(|(mut id, v, mut action, mut actor, at)| {
                    // Legacy imports may contain arbitrary text. Mask only
                    // the display copy, including undelivered audit rows.
                    memory::mask_field(&mut action);
                    memory::mask_field(&mut actor);
                    if memory::contains_credential(&id) {
                        // Versions are unique in a workspace. Preserve stable
                        // row identity without deriving a hash of the secret.
                        id = format!("redacted-event-{v}");
                    }
                    json!({"id":id,"version":v.to_string(),"action":action,"actor":actor,"at":at})
                })
                .collect::<Vec<_>>()
        ))
    }

    async fn activity_settings(&self, w: &str) -> Answer {
        let (days, entries, cleared, version): (i64, i64, i64, i64) =
            sqlx::query_as("SELECT days,entries,cleared,version FROM activity_window WHERE slug=?")
                .bind(w)
                .fetch_one(&self.pool)
                .await
                .map_err(err)?;
        Ok(json!({
            "days":days,"entries":entries,"cleared_through":cleared.to_string(),
            "version":version.to_string()
        }))
    }

    pub(crate) async fn activity(
        &self,
        w: &str,
        v: i64,
        action: Action,
        args: &Args,
        time: i64,
    ) -> Answer {
        if action == Action::ActivitySettings {
            return self.activity_settings(w).await;
        }
        if required(args, "confirm")? != w || required(args, "version")? != v.to_string() {
            return Err("confirm the current workspace and activity version".into());
        }
        let data = if action == Action::ActivityExport {
            let hidden = memory::contains_credential(w);
            let workspace = if hidden { memory::MASK } else { w };
            let rows = self.activity_rows(w, v.saturating_add(1), 5000).await?;
            let bytes = serde_json::to_vec_pretty(&json!({
                "schema":1,"workspace":workspace,"through":v.to_string(),"exported_at":time,"events":rows
            }))
            .map_err(err)?;
            if bytes.len() > 8 * 1024 * 1024 {
                return Err("activity export exceeds 8 MiB".into());
            }
            Some((bytes, if hidden { "redacted" } else { w }))
        } else {
            None
        };

        let mut tx = self.pool.begin().await.map_err(err)?;
        // A conditional version bump serializes a settings change with other
        // commands without re-running task, billing or workflow transitions.
        let changed = sqlx::query("UPDATE spaces SET version=version+1 WHERE slug=? AND version=?")
            .bind(w)
            .bind(v)
            .execute(&mut *tx)
            .await
            .map_err(err)?;
        if changed.rows_affected() != 1 {
            return Err("activity changed, refresh before continuing".into());
        }
        match action {
            Action::ActivityConfig => {
                let days = required(args, "days")?
                    .parse::<u16>()
                    .ok()
                    .filter(|n| (1..=3650).contains(n))
                    .ok_or("choose 1 to 3650 days")?;
                let entries = required(args, "entries")?
                    .parse::<u16>()
                    .ok()
                    .filter(|n| (1..=5000).contains(n))
                    .ok_or("choose 1 to 5000 entries")?;
                sqlx::query("UPDATE activity_limits SET days=?,entries=? WHERE slug=?")
                    .bind(i64::from(days))
                    .bind(i64::from(entries))
                    .bind(w)
                    .execute(&mut *tx)
                    .await
                    .map_err(err)?;
            }
            Action::ActivityClear | Action::ActivityRecover => {
                let cleared = if action == Action::ActivityClear {
                    v
                } else {
                    0
                };
                sqlx::query("UPDATE activity_limits SET cleared=? WHERE slug=?")
                    .bind(cleared)
                    .bind(w)
                    .execute(&mut *tx)
                    .await
                    .map_err(err)?;
            }
            Action::ActivityExport => (),
            _ => return Err("unknown activity action".into()),
        }
        let event = if data.is_some() {
            format!("{}-requested", action.name())
        } else {
            action.name().to_owned()
        };
        let correlation = uid();
        sqlx::query("INSERT INTO audit VALUES(?,?,?,?,?,?,0)")
            .bind(&correlation)
            .bind(w)
            .bind("owner")
            .bind(event)
            .bind(time)
            .bind(v + 1)
            .execute(&mut *tx)
            .await
            .map_err(err)?;
        // Rebuild only this workspace's projection, including the control
        // event. The new materialization and audit marker commit together.
        sqlx::query("DELETE FROM activity WHERE slug=?")
            .bind(w)
            .execute(&mut *tx)
            .await
            .map_err(err)?;
        sqlx::query(
            "INSERT INTO activity SELECT a.correlation,a.slug,a.version,a.action,a.actor,a.at
             FROM audit a JOIN activity_window w ON a.slug=w.slug
             WHERE a.slug=? AND a.version>w.floor_version AND a.at>?-86400*w.days",
        )
        .bind(w)
        .bind(time)
        .execute(&mut *tx)
        .await
        .map_err(err)?;
        sqlx::query("UPDATE audit SET delivered=1 WHERE slug=? AND delivered=0")
            .bind(w)
            .execute(&mut *tx)
            .await
            .map_err(err)?;
        tx.commit().await.map_err(err)?;

        if let Some((bytes, label)) = data {
            let path = self
                .root
                .join(format!("activity-{label}-{correlation}.json"));
            let mut options = tokio::fs::OpenOptions::new();
            options.write(true).create_new(true);
            #[cfg(unix)]
            options.mode(0o600);
            let mut file = options.open(&path).await.map_err(err)?;
            file.write_all(&bytes).await.map_err(err)?;
            file.sync_all().await.map_err(err)?;
            return Ok(
                json!({"path":path,"id":correlation,"privacy":"Private activity metadata. Plaintext JSON."}),
            );
        }
        self.activity_settings(w).await
    }
}
