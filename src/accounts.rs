use crate::notes::Repository;

#[laravel::model::model(table = "users")]
struct Account {
    pub id: i64,
    pub username: String,
    #[serde(skip)]
    pub password_hash: Option<String>,
}

use crate::storage::{Result as DbResult, Session};
use laravel::{
    db::{self, col, table},
    model::model,
};

#[model(table = "browser_sessions")]
struct BrowserSession {
    #[key]
    #[serde(skip)]
    pub hash: String,
    pub user_id: i64,
    pub expires: i64,
}

// Session authentication never needs the password hash.
#[model(table = "users")]
struct SessionOwner {
    pub id: i64,
    pub username: String,
    pub time_zone: Option<String>,
}

pub(crate) fn session_owner(
    db: &Session,
    digest: &str,
) -> DbResult<Option<(i64, String, Option<String>)>> {
    Ok(db
        .orm(async {
            // Look up the indexed digest first. A correlated EXISTS on users
            // would scan the entire account list on each request.
            let user = BrowserSession::query()
                .filter(BrowserSession::hash.eq(digest) & db::raw!("expires > unixepoch()"))
                .select_column(BrowserSession::user_id);
            SessionOwner::query()
                .filter(SessionOwner::id.is_in(user))
                .first()
                .await
        })?
        .map(|user| (user.id, user.username, user.time_zone)))
}

pub(crate) fn revoke_session(db: &Session, digest: &str) -> DbResult<()> {
    db.orm(async {
        BrowserSession::query()
            .filter(BrowserSession::hash.eq(digest))
            .delete()
            .await
    })?;
    Ok(())
}
pub(crate) fn expire_sessions(db: &Session) -> DbResult<()> {
    db.orm(async {
        BrowserSession::query()
            .filter(db::raw!("expires <= unixepoch()"))
            .delete()
            .await
    })?;
    Ok(())
}

pub(crate) fn configured(db: &Session) -> DbResult<bool> {
    db.orm(async {
        Account::query()
            .filter(Account::id.eq(1_i64) & Account::password_hash.is_not_null())
            .exists()
            .await
    })
}

pub(crate) fn credential(db: &Session, id: i64) -> DbResult<Option<String>> {
    Ok(db
        .orm(async {
            Account::query()
                .filter(Account::id.eq(id))
                .value(Account::password_hash)
                .await
        })?
        .flatten())
}

pub(crate) fn owner_state(db: &Session) -> DbResult<(bool, bool)> {
    let owner = db
        .orm(async { Account::query().find(1_i64).await })?
        .ok_or(crate::storage::Error::Missing)?;
    Ok((owner.username.is_empty(), owner.password_hash.is_some()))
}

pub(crate) fn exists(db: &Session, name: &str) -> DbResult<bool> {
    db.orm(async {
        Account::query()
            .filter(Account::username.eq(name))
            .exists()
            .await
    })
}

pub(crate) fn seed_name(db: &Session, reserve: bool) -> DbResult<()> {
    db.orm(async {
        let owner =
            Account::query().filter(Account::id.eq(1_i64) & Account::password_hash.is_null());
        if reserve {
            owner
                .filter(Account::username.eq(""))
                .update()
                .username("owner")
                .await
        } else {
            owner.update().username("").await
        }
    })?;
    Ok(())
}
pub(crate) fn claim(db: &Session, name: &str, encoded: &str) -> DbResult<()> {
    db.orm(async {
        Account::query()
            .filter(
                Account::id.eq(1_i64) & Account::username.eq("") & Account::password_hash.is_null(),
            )
            .update()
            .username(name)
            .password_hash(encoded)
            .await
    })?;
    Ok(())
}
pub(crate) fn insert(db: &Session, name: &str, encoded: &str) -> DbResult<()> {
    db.orm(async {
        Account::create()
            .username(name)
            .password_hash(encoded)
            .await
    })?;
    Ok(())
}
pub(crate) fn import_password(db: &Session, encoded: &str) -> DbResult<bool> {
    Ok(db.orm(async {
        Account::query()
            .filter(
                Account::id.eq(1_i64)
                    & (Account::password_hash.is_null() | Account::password_hash.eq(encoded)),
            )
            .update()
            .password_hash(encoded)
            .await
    })? > 0)
}
pub(crate) fn change_password(db: &Session, name: &str, encoded: &str) -> DbResult<()> {
    // RETURNING identifies the affected account even when a trigger revokes sessions.
    let id: i64 = db.one(
        "UPDATE users SET password_hash=? WHERE username=? RETURNING id",
        crate::storage::bind![encoded, name],
    )?;
    db.orm(async {
        table("oauth_grants")
            .filter(col("user_id").eq(id))
            .delete()
            .await
    })?;
    Ok(())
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

#[tokio::test]
async fn session_owner_excludes_expired_sessions_and_hashes() -> anyhow::Result<()> {
    std::fs::create_dir_all("tmp")?;
    let dir = tempfile::tempdir_in("tmp")?;
    let (repo, _) =
        Repository::open(dir.path(), &url::Url::parse("https://example.com/mcp")?).await?;
    let db = repo.connect()?;
    db.batch("INSERT INTO browser_sessions(hash,user_id,expires) VALUES('expired',1,0),('current',1,unixepoch()+60)")?;
    assert!(session_owner(&db, "expired")?.is_none());
    let owner = session_owner(&db, "current")?.unwrap();
    assert_eq!(owner.0, 1);
    let session = db
        .orm(async {
            BrowserSession::query()
                .filter(BrowserSession::hash.eq("current"))
                .first()
                .await
        })?
        .unwrap();
    assert!(serde_json::to_value(session)?.get("hash").is_none());
    revoke_session(&db, "current")?;
    assert!(session_owner(&db, "current")?.is_none());
    Ok(())
}
