use crate::notes::Repository;

#[laravel::model::model(table = "users")]
struct Account {
    pub id: i64,
    pub username: String,
    #[serde(skip)]
    pub password_hash: Option<String>,
}

async fn account(name: &str) -> laravel::Result<Option<Account>> {
    let candidates = Account::query()
        .filter(
            Account::password_hash.is_not_null()
                & (Account::username.eq(name) | Account::id.eq(1_i64)),
        )
        .get()
        .await?;
    Ok(candidates
        .into_iter()
        .max_by_key(|user| user.username == name))
}

pub(crate) enum Authentication {
    Unconfigured,
    Invalid,
    Verified(i64, String),
}

/// Browser and OAuth sign-ins use the same fallback hash for unknown names.
pub(crate) async fn authenticate(
    repo: &Repository,
    name: &str,
    password: String,
    permit: tokio::sync::OwnedSemaphorePermit,
) -> anyhow::Result<Authentication> {
    let user = repo
        .application
        .scope(async || account(name).await)
        .await
        .map_err(crate::storage::Error::from)?;
    let Some(Account {
        id,
        username,
        password_hash: Some(encoded),
        ..
    }) = user
    else {
        return Ok(Authentication::Unconfigured);
    };
    let known = username == name;
    Ok(tokio::task::spawn_blocking(move || {
        let _permit = permit;
        if crate::password::matches(&encoded, &password) && known {
            Authentication::Verified(id, encoded)
        } else {
            Authentication::Invalid
        }
    })
    .await?)
}

#[tokio::test]
async fn account_model_prioritizes_named_users_and_omits_hashes() -> anyhow::Result<()> {
    std::fs::create_dir_all("tmp")?;
    let dir = tempfile::tempdir_in("tmp")?;
    let (repo, app) =
        crate::notes::Repository::open(dir.path(), &url::Url::parse("https://example.com/mcp")?)
            .await?;
    let db = repo.connect()?;
    db.execute(
        "UPDATE users SET username='owner',password_hash='fallback' WHERE id=1",
        [],
    )?;
    crate::password::insert(&db, "alex", "fixture")?;
    app.scope(async || -> anyhow::Result<()> {
        use std::sync::{
            Arc,
            atomic::{AtomicUsize, Ordering},
        };
        let count = Arc::new(AtomicUsize::new(0));
        let calls = count.clone();
        laravel::db::listen(move |_| {
            calls.fetch_add(1, Ordering::Relaxed);
        });
        let user = account("alex").await.unwrap().unwrap();
        assert_eq!(user.username, "alex");
        assert_eq!(user.password_hash.as_deref(), Some("fixture"));
        assert_eq!(
            serde_json::to_value(&user)?,
            serde_json::json!({"id":user.id, "username":"alex"})
        );
        assert_eq!(account("unknown").await.unwrap().unwrap().username, "owner");
        assert_eq!(count.load(Ordering::Relaxed), 2);
        Ok(())
    })
    .await
}
