//! Local Windows releases used CRLF for only the final line ending of
//! migrations 1 and 5. Git stores LF. Preserve installed SQLx checksums
//! and accept only the two exact scripts for each of those versions.
use sqlx::{
    SqlitePool,
    migrate::{MigrateError, Migration},
};

pub(super) async fn run(pool: &SqlitePool) -> Result<(), MigrateError> {
    let mut migrator = sqlx::migrate!();
    let mut retried = 0;
    loop {
        match migrator.run(pool).await {
            Err(MigrateError::VersionMismatch(version @ (1 | 5))) if version > retried => {
                // SQLx validates in version order. Try the other final newline
                // once per known version. SQLx still verifies the entire SQL.
                let script = migrator
                    .migrations
                    .to_mut()
                    .iter_mut()
                    .find(|m| m.version == version)
                    .ok_or(MigrateError::VersionMissing(version))?;
                let alternate = if let Some(sql) = script.sql.strip_suffix("\r\n") {
                    format!("{sql}\n")
                } else if let Some(sql) = script.sql.strip_suffix('\n') {
                    format!("{sql}\r\n")
                } else {
                    return Err(MigrateError::VersionMismatch(version));
                };
                *script = Migration::new(
                    version,
                    script.description.clone(),
                    script.migration_type,
                    alternate.into(),
                    script.no_tx,
                );
                retried = version;
            }
            result => return result,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::migrate::Migrate;

    #[tokio::test]
    async fn both_historical_endings_survive_reopen_without_rewriting_history() {
        for endings in [
            ["\n", "\n"],
            ["\r\n", "\n"],
            ["\n", "\r\n"],
            ["\r\n", "\r\n"],
        ] {
            let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
            let mut historical = sqlx::migrate!();
            for (version, ending) in [(1, endings[0]), (5, endings[1])] {
                let m = &mut historical.migrations.to_mut()[version - 1];
                assert_eq!(m.version, version as i64);
                let sql = format!("{}{ending}", m.sql.trim_end_matches(['\r', '\n']));
                *m = Migration::new(
                    m.version,
                    m.description.clone(),
                    m.migration_type,
                    sql.into(),
                    m.no_tx,
                );
            }
            historical.run(&pool).await.unwrap();
            run(&pool).await.unwrap();
            // The original client still opens the same DB.
            historical.run(&pool).await.unwrap();
            assert_eq!(
                pool.acquire()
                    .await
                    .unwrap()
                    .list_applied_migrations()
                    .await
                    .unwrap()
                    .len(),
                historical.iter().count()
            );
        }
    }

    #[tokio::test]
    async fn changed_sql_and_unrelated_final_newlines_still_fail() {
        for version in [1, 2, 5] {
            let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
            let mut historical = sqlx::migrate!();
            let m = &mut historical.migrations.to_mut()[version - 1];
            let sql = if version == 2 {
                format!("{}\r\n", m.sql.trim_end_matches(['\r', '\n']))
            } else {
                format!("{}\n-- changed SQL\n", m.sql)
            };
            *m = Migration::new(
                m.version,
                m.description.clone(),
                m.migration_type,
                sql.into(),
                m.no_tx,
            );
            historical.run(&pool).await.unwrap();
            assert!(
                matches!(run(&pool).await,Err(MigrateError::VersionMismatch(v)) if v == version as i64)
            );
        }
    }
}
