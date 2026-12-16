use contracts::Request;
use engine::{Answer, Args, Desk};
use sqlx::{SqlitePool, sqlite::SqliteConnectOptions};
#[tokio::test]
async fn upgrade_v1_and_redeliver() -> Answer<()> {
    let dir = tempfile::tempdir().unwrap();
    let old = dir.path().join("old");
    std::fs::create_dir(&old).unwrap();
    std::fs::write(
        old.join("0001_workspace.sql"),
        include_bytes!("../migrations/0001_workspace.sql"),
    )
    .unwrap();
    let pool = SqlitePool::connect_with(
        SqliteConnectOptions::new()
            .filename(dir.path().join("desk.sqlite"))
            .create_if_missing(true),
    )
    .await
    .unwrap();
    sqlx::migrate::Migrator::new(old)
        .await
        .unwrap()
        .run(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO spaces VALUES('one',1,'{\"workspace\":\"one\"}')")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO audit VALUES('first','one','owner','init',1,1,1)")
        .execute(&pool)
        .await
        .unwrap();
    pool.close().await;
    let d = Desk::at(dir.path().into(), || 10).await?;
    let query = || Request {
        workspace: "one".into(),
        action: "history".into(),
        args: Args::new(),
    };
    let log = d.call(query()).await?;
    assert_eq!(log[0]["id"], "first");
    let pool = SqlitePool::connect_with(
        SqliteConnectOptions::new().filename(dir.path().join("desk.sqlite")),
    )
    .await
    .unwrap();
    sqlx::query("UPDATE audit SET delivered=0")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(log, d.call(query()).await?);
    Ok(())
}
