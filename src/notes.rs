use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, OpenFlags, OptionalExtension, TransactionBehavior, params};
use serde_json::{Value, json};
use std::{
    fs,
    os::unix::fs::OpenOptionsExt as _,
    path::{Path, PathBuf},
    time::Duration,
};

#[derive(Clone)]
pub struct Repository {
    pub(crate) application: laravel::Application,
    path: PathBuf,
    origin: String,
}

// Only an explicitly scoped notebook can run note and folder operations.
pub struct Notebook {
    pub(crate) access: Option<crate::auth::ToolAccess>,
    db: Repository,
    pub(crate) actor: i64,
    pub(crate) workspace_id: i64,
}

pub fn default_directory(home: &Path) -> Result<PathBuf> {
    let current = home.join(".mimepad");
    let previous = home.join("notes");
    if !current.join("mimepad.sqlite3").try_exists()?
        && previous.join("mimepad.sqlite3").try_exists()?
    {
        return Ok(previous);
    }
    Ok(current)
}

pub fn validate_folder(name: &str) -> Result<()> {
    ensure!(
        !name.is_empty() && !name.starts_with('.') && !name.contains(['/', '\0']),
        "expected a visible folder name without slash or NUL"
    );
    Ok(())
}

impl Repository {
    // Older servers can write to a v11 database between two setup attempts.
    pub(crate) fn seed_has_data(db: &Connection) -> Result<bool> {
        Ok(db.query_row(
            "SELECT EXISTS(SELECT 1 FROM users WHERE id<>1)
            OR EXISTS(SELECT 1 FROM workspaces WHERE personal_owner IS NOT 1)
            OR EXISTS(SELECT 1 FROM folders)
            OR EXISTS(SELECT 1 FROM notes)
            OR EXISTS(SELECT 1 FROM drawings)
            OR EXISTS(SELECT 1 FROM attachments)
            OR EXISTS(SELECT 1 FROM trash)
            OR EXISTS(SELECT 1 FROM oauth_grants)
            OR EXISTS(SELECT 1 FROM browser_sessions)",
            [],
            |r| r.get(0),
        )?)
    }

    #[cfg(test)]
    pub async fn open(root: &Path, resource: &url::Url) -> Result<(Self, laravel::Application)> {
        Self::open_configured(root, resource, false).await
    }

    pub async fn open_configured(
        root: &Path,
        resource: &url::Url,
        reserve_legacy_identity: bool,
    ) -> Result<(Self, laravel::Application)> {
        fs::create_dir_all(root)?;
        let root = root.canonicalize()?;
        let path = root.join("mimepad.sqlite3");
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)
        {
            Ok(_) => (),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => ensure!(
                path.symlink_metadata()?.is_file(),
                "expected a regular database file"
            ),
            Err(e) => return Err(e.into()),
        }
        let lock = fs::File::open(&root)?;
        lock.lock()?;
        let mut db = Self::open_file(&path)?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let version: i64 = tx.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        let app: i64 = tx.query_row("PRAGMA application_id", [], |row| row.get(0))?;
        if version == 0 && app == 0 {
            let count: i64 =
                tx.query_row("SELECT count(*) FROM sqlite_schema", [], |r| r.get(0))?;
            ensure!(
                count == 0,
                "database already contains an unrecognized schema"
            );
            tx.execute_batch(include_str!("schema.sql"))?;
        } else if app == 1296649537 && version == 5 {
            tx.execute_batch("ALTER TABLE oauth_grants ADD COLUMN scope TEXT NOT NULL DEFAULT 'notes'; PRAGMA user_version=7;")?;
        } else if app == 1296649537 && version == 6 {
            tx.execute_batch("UPDATE oauth_grants SET scope='notes agents' WHERE scope='notes coding'; PRAGMA user_version=7;")?;
        } else {
            ensure!(
                matches!(version, 7..=12) && app == 1296649537,
                "unrecognized MimePad database version"
            );
        }
        if version >= 8 {
            let baseline: i64 = tx.query_row(
                "SELECT count(*) FROM migrations WHERE migration='2026_12_19_000001_private_notebooks'",
                [], |r|r.get(0)
            )?;
            ensure!(baseline == 1, "missing migration history");
            let workspaces: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM migrations WHERE migration='2026_12_20_000002_workspaces')",
                [], |r|r.get(0)
            )?;
            ensure!(
                workspaces == (version >= 10),
                "inconsistent workspace migration history"
            );
            let migrated:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM migrations WHERE migration='2026_12_19_000002_notebook')",[],|r|r.get(0))?;
            ensure!(
                migrated == (version >= 9),
                "inconsistent notebook migration history"
            );
        }
        tx.commit()?;
        let app = crate::app::boot(&path, resource).await?;
        let repo = Self {
            path,
            origin: resource.origin().ascii_serialization(),
            application: app.clone(),
        };
        ensure!(
            db.query_row("PRAGMA user_version", [], |row| row.get::<_, i64>(0))? == 12,
            "incomplete migrations"
        );
        ensure!(
            !db.prepare("PRAGMA foreign_key_check")?.exists([])?,
            "invalid foreign keys"
        );
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        // Only a brand-new local database can offer the seed notebook for setup.
        // An empty username is outside the set accepted by every sign-in and creation flow.
        if reserve_legacy_identity
            || (version != 0
                && tx
                    .prepare("SELECT 1 FROM users WHERE id=1 AND username=''")?
                    .exists([])?
                && Self::seed_has_data(&tx)?)
        {
            tx.execute("UPDATE users SET username='owner' WHERE id=1 AND username='' AND password_hash IS NULL", [])?;
        } else if version == 0 {
            tx.execute(
                "UPDATE users SET username='' WHERE id=1 AND password_hash IS NULL",
                [],
            )?;
        }
        if tx.execute("DELETE FROM pending_image_index", [])? != 0 {
            let mut query = tx.prepare(
                "SELECT workspace_id,id,content FROM notes WHERE instr(content,'/api/')>0",
            )?;
            let mut rows = query.query([])?;
            while let Some(row) = rows.next()? {
                crate::images::note_refs(
                    &tx,
                    row.get(0)?,
                    row.get(1)?,
                    &row.get::<_, String>(2)?,
                    &repo.origin,
                    None,
                )?;
            }
        }
        tx.commit()?;
        Ok((repo, app))
    }

    pub fn workspace(&self, actor: i64, workspace_id: i64) -> Notebook {
        Notebook {
            access: None,
            db: self.clone(),
            actor,
            workspace_id,
        }
    }

    pub fn for_user(&self, user_id: i64) -> Result<Notebook> {
        let workspace_id = self.connect()?.query_row(
            "SELECT id FROM workspaces WHERE personal_owner=?",
            [user_id],
            |r| r.get(0),
        )?;
        Ok(Notebook {
            access: None,
            db: self.clone(),
            actor: user_id,
            workspace_id,
        })
    }

    pub(crate) fn database(&self) -> Result<crate::storage::Session> {
        Ok(crate::storage::Session::open(&self.path)?)
    }

    pub fn connect(&self) -> Result<Connection> {
        Self::open_file(&self.path)
    }

    fn open_file(path: &Path) -> Result<Connection> {
        let db = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NOFOLLOW,
        )?;
        db.busy_timeout(Duration::from_secs(5))?;
        db.execute_batch("PRAGMA foreign_keys=ON;")?;
        Ok(db)
    }
}

impl Notebook {
    pub(crate) fn address(&self, db: &Connection) -> Result<String> {
        let slug: String = db.query_row(
            "SELECT slug FROM workspaces WHERE id=?",
            [self.workspace_id],
            |r| r.get(0),
        )?;
        Ok(format!("{}/w/{slug}", self.origin()))
    }

    pub fn origin(&self) -> &str {
        &self.db.origin
    }

    pub(crate) fn connect(&self) -> Result<Connection> {
        self.db.connect()
    }

    pub fn create_folder(&self, folder: &str) -> Result<Value> {
        validate_folder(folder)?;
        let mut db = self.connect()?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        self.authorize(&tx, crate::library::policy::Permission::Edit)?;
        ensure!(Self::unrestricted(&tx)?, "unavailable");
        let inserted = tx.execute(
            "INSERT INTO folders(workspace_id,name) VALUES(?,?) ON CONFLICT(workspace_id,name) DO NOTHING",
            params![self.workspace_id, folder],
        )?;
        tx.commit()?;
        ensure!(inserted == 1, "already_exists: {folder}");
        Ok(json!({"folder": folder}))
    }

    pub fn folders(&self, prefix: &str) -> Result<Vec<String>> {
        let db = self.tool_read()?;
        let mut query = db.prepare(
            "SELECT name FROM visible_folders WHERE workspace_id=?2 AND instr(name,?1)=1 ORDER BY name",
        )?;
        Ok(query
            .query_map(params![prefix, self.workspace_id], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub fn read(&self, note_id: i64, offset: usize, limit: usize) -> Result<Value> {
        ensure!(offset > 0 && limit > 0, "offset and limit must be positive");
        let (folder, source, title, created_at, updated_at, revision) = self
            .tool_read()?
            .query_row(
                "SELECT folder,content,title,created_at,updated_at,revision FROM notes WHERE id=? AND workspace_id=? AND trash_id IS NULL AND (workspace_id,folder) IN (SELECT workspace_id,name FROM visible_folders)",
                [note_id,self.workspace_id],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, i64>(3)?,
                        r.get::<_, i64>(4)?,
                        r.get::<_, i64>(5)?,
                    ))
                },
            )
            .optional()?
            .context("note does not exist")?;
        let mut content = String::new();
        let mut end = None;
        let mut total = 0;
        for (i, line) in source.lines().enumerate() {
            total = i + 1;
            if total >= offset && total - offset < limit {
                use std::fmt::Write;
                writeln!(content, "{total}\t{line}")?;
                end = Some(total);
            }
        }
        Ok(
            json!({"folder":folder,"note_id":note_id,"revision":revision,"title":title,"content":content,"totalLines":total,"createdAt":created_at,"updatedAt":updated_at,
            "startLine":end.map(|_| offset),"endLine":end}),
        )
    }

    pub fn create(&self, folder: &str, title: Option<&str>, content: &str) -> Result<Value> {
        validate_folder(folder)?;
        let mut db = self.connect()?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        self.authorize(&tx, crate::library::policy::Permission::Edit)?;
        self.allow_destination(&tx, folder)?;
        tx.execute(
            "INSERT OR IGNORE INTO folders(workspace_id,name) VALUES(?,?)",
            params![self.workspace_id, folder],
        )?;
        let (note_id, revision): (i64, i64) = tx.query_row(
            "INSERT INTO notes(workspace_id,folder,title,content) VALUES(?,?,?,?) RETURNING id,revision",
            params![
                self.workspace_id,
                folder,
                title.unwrap_or("Untitled"),
                content
            ],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        crate::images::note_refs(
            &tx,
            self.workspace_id,
            note_id,
            content,
            self.origin(),
            Some((self, "")),
        )?;
        let url = format!("{}/notes/{note_id}", self.address(&tx)?);
        tx.commit()?;
        Ok(json!({"folder":folder,"note_id":note_id,"revision":revision,"url":url}))
    }

    pub fn edit(&self, note_id: i64, revision: i64, patch: &str) -> Result<Value> {
        let hunks = crate::patch::parse(patch)?;
        let mut db = self.connect()?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        self.authorize(&tx, crate::library::policy::Permission::Edit)?;
        let (source, current): (String, i64) = tx
            .query_row(
                "SELECT content,revision FROM notes WHERE id=? AND workspace_id=? AND trash_id IS NULL AND (workspace_id,folder) IN (SELECT workspace_id,name FROM visible_folders)",
                [note_id, self.workspace_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?
            .context("note does not exist")?;
        if current != revision {
            return Err(crate::library::Conflict.into());
        }
        let updated = crate::patch::apply(&source, &hunks)?;
        let revision =
            crate::library::write_note(self, &tx, note_id, revision, &updated, Some(&source))?;
        let url = format!("{}/notes/{note_id}", self.address(&tx)?);
        tx.commit()?;
        Ok(json!({"note_id":note_id,"url":url,"revision":revision,"hunksApplied":hunks.len()}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn notebook_schema_survives_restart() -> Result<()> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tmp");
        fs::create_dir_all(&root)?;
        let dir = tempfile::tempdir_in(root)?;
        let url = url::Url::parse("https://example.com/mcp")?;
        for _ in 0..2 {
            let (repo, _) = Repository::open(dir.path(), &url).await?;
            let db = repo.connect()?;
            assert_eq!(
                db.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))?,
                12
            );
            db.prepare("SELECT scene, revision, trash_id FROM drawings")?;
            db.prepare("SELECT revision,auto_title,starred,trash_id FROM notes")?;
            db.prepare("SELECT digest,bytes FROM attachments")?;
            db.prepare("SELECT time_zone FROM users")?;
        }
        Ok(())
    }

    #[tokio::test]
    async fn retry_v8_cutover_keeps_private_notes() -> Result<()> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tmp");
        fs::create_dir_all(&root)?;
        let dir = tempfile::tempdir_in(root)?;
        let url = url::Url::parse("https://example.com/mcp")?;
        let db = Connection::open(dir.path().join("mimepad.sqlite3"))?;
        db.execute_batch(include_str!("schema.sql"))?;
        db.execute_batch("CREATE TABLE attachments(blocker TEXT)")?;
        assert!(Repository::open(dir.path(), &url).await.is_err());
        assert_eq!(
            db.query_row("PRAGMA user_version", [], |row| row.get::<_, i64>(0))?,
            8
        );
        db.execute_batch("DROP TABLE attachments; INSERT INTO users(username) VALUES('alice');
         INSERT INTO folders VALUES(2,'shared'); INSERT INTO notes VALUES(77,2,'shared','title','body',11,22)")?;
        let repo = Repository::open(dir.path(), &url).await?.0;
        assert!(repo.for_user(1)?.read(77, 1, 1).is_err());
        let note = repo.for_user(2)?.read(77, 1, 1)?;
        assert_eq!(note["content"], "1\tbody\n");
        assert_eq!(note["updatedAt"], 22);
        Ok(())
    }

    #[tokio::test]
    async fn mcp_edits_advance_browser_revision() -> Result<()> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tmp");
        fs::create_dir_all(&root)?;
        let dir = tempfile::tempdir_in(root)?;
        let repo = Repository::open(dir.path(), &url::Url::parse("https://example.com/mcp")?)
            .await?
            .0;
        let owner = repo.for_user(1)?;
        let id = owner.create("work", None, "before")?["note_id"]
            .as_i64()
            .unwrap();
        repo.connect()?
            .execute("UPDATE notes SET auto_title=1 WHERE id=?", [id])?;
        owner.edit(id, 1, "*** Begin Patch\n@@\n-before\n+after\n*** End Patch")?;
        assert_eq!(owner.read(id, 1, 1)?["title"], "after");
        assert_eq!(
            repo.connect()?
                .query_row("SELECT revision FROM notes WHERE id=?", [id], |r| r
                    .get::<_, i64>(0))?,
            2
        );
        Ok(())
    }

    #[tokio::test]
    async fn reject_older_format_without_changing_database() -> Result<()> {
        let scratch = Path::new(env!("CARGO_MANIFEST_DIR")).join("tmp");
        fs::create_dir_all(&scratch)?;
        let dir = tempfile::tempdir_in(scratch)?;
        let path = dir.path().join("mimepad.sqlite3");
        let db = Connection::open(&path)?;
        db.execute_batch(
            "PRAGMA application_id=1296649537; PRAGMA user_version=2;
                          CREATE TABLE original(value TEXT); INSERT INTO original VALUES('saved');",
        )?;
        drop(db);
        let before = fs::read(&path)?;
        assert!(
            Repository::open(dir.path(), &url::Url::parse("https://example.com/mcp")?)
                .await
                .is_err()
        );
        assert_eq!(fs::read(path)?, before);
        Ok(())
    }

    #[tokio::test]
    async fn upgrade_preserves_data_and_isolates_users() -> Result<()> {
        let scratch = Path::new(env!("CARGO_MANIFEST_DIR")).join("tmp");
        fs::create_dir_all(&scratch)?;
        let url = url::Url::parse("https://example.com/mcp")?;
        for version in [5, 6, 7] {
            let dir = tempfile::tempdir_in(&scratch)?;
            let db = Connection::open(dir.path().join("mimepad.sqlite3"))?;
            db.execute_batch(include_str!("schema.sql"))?;
            db.execute_batch("INSERT INTO folders VALUES('work'),('empty');
                INSERT INTO notes VALUES(42,'work','title','secret',123,456);
                INSERT INTO oauth_grants VALUES(3,'client','resource','redirect','notes coding','challenge','digest',888,1);
                INSERT INTO oauth_tokens VALUES('access-hash',3,'access',999,0),('refresh-hash',3,'refresh',999,0);")?;
            if version == 5 {
                db.execute_batch("ALTER TABLE oauth_grants DROP COLUMN scope")?;
            }
            db.pragma_update(None, "user_version", version)?;
            let database = Repository::open(dir.path(), &url).await?.0;
            let owner = database.for_user(1)?;
            assert_eq!(owner.folders("")?, ["empty", "work"]);
            let note = owner.read(42, 1, 1)?;
            assert_eq!(note["content"], "1\tsecret\n");
            assert_eq!(note["createdAt"], 123);
            assert_eq!(note["updatedAt"], 456);
            assert_eq!(
                db.query_row(
                    "SELECT scope FROM oauth_grants WHERE id=3 AND user_id=1",
                    [],
                    |r| r.get::<_, String>(0)
                )?,
                match version {
                    5 => "notes",
                    6 => "notes agents",
                    _ => "notes coding",
                }
            );
            assert_eq!(db.query_row("SELECT count(*) FROM oauth_tokens WHERE grant_id=3 AND hash IN ('access-hash','refresh-hash')",[],|r|r.get::<_,i64>(0))?,2);
            crate::password::insert(&db, "alice", "test-hash")?;
            let alice = database.for_user(2)?;
            assert!(alice.folders("")?.is_empty());
            assert!(alice.read(42, 1, 1).is_err());
            assert!(
                alice
                    .edit(
                        42,
                        1,
                        "*** Begin Patch\n@@\n-secret\n+changed\n*** End Patch"
                    )
                    .is_err()
            );
            assert!(crate::search::grep(&alice, Some("work"), vec!["secret".into()]).is_err());
            alice.create("work", None, "mine")?;
            assert_eq!(alice.folders("wo")?, ["work"]);
            for filter in [None, Some("work")] {
                for args in [vec!["secret".into()], vec!["secret".into(), "42".into()]] {
                    assert_eq!(
                        crate::search::grep(&alice, filter, args)?["lines"],
                        json!([])
                    );
                }
            }
            assert_eq!(
                Repository::open(dir.path(), &url)
                    .await?
                    .0
                    .for_user(1)?
                    .read(42, 1, 1)?,
                note
            );
            crate::password::save(&database, "alice", "new")?;
            assert_eq!(
                db.query_row("SELECT count(*) FROM oauth_tokens", [], |r| r
                    .get::<_, i64>(0))?,
                2
            );
            crate::password::save(&database, "owner", "new")?;
            assert_eq!(
                db.query_row("SELECT count(*) FROM oauth_tokens", [], |r| r
                    .get::<_, i64>(0))?,
                0
            );
        }
        Ok(())
    }

    #[tokio::test]
    async fn failed_migration_can_retry() -> Result<()> {
        let scratch = Path::new(env!("CARGO_MANIFEST_DIR")).join("tmp");
        fs::create_dir_all(&scratch)?;
        let dir = tempfile::tempdir_in(scratch)?;
        let url = url::Url::parse("https://example.com/mcp")?;
        let db = Connection::open(dir.path().join("mimepad.sqlite3"))?;
        db.execute_batch(include_str!("schema.sql"))?;
        db.execute_batch(
            "INSERT INTO folders VALUES('old'); CREATE TABLE private_tokens(blocker TEXT)",
        )?;
        assert!(Repository::open(dir.path(), &url).await.is_err());
        assert_eq!(
            db.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))?,
            7
        );
        assert_eq!(
            db.query_row("SELECT count(*) FROM migrations", [], |r| r
                .get::<_, i64>(0))?,
            0
        );
        db.execute_batch("DROP TABLE private_tokens")?;
        assert_eq!(
            Repository::open(dir.path(), &url)
                .await?
                .0
                .for_user(1)?
                .folders("")?,
            ["old"]
        );
        Ok(())
    }

    #[tokio::test]
    async fn track_note_timestamps() -> Result<()> {
        let scratch = Path::new(env!("CARGO_MANIFEST_DIR")).join("tmp");
        fs::create_dir_all(&scratch)?;
        let dir = tempfile::tempdir_in(scratch)?;
        let repo = Repository::open(dir.path(), &url::Url::parse("https://example.com/mcp")?)
            .await?
            .0
            .for_user(1)?;
        let id = repo.create("work", None, "first")?["note_id"]
            .as_i64()
            .unwrap();
        let read = || repo.read(id, 1, 1);
        let created = read()?;
        assert_eq!(created["content"], "1\tfirst\n");
        assert!(created["createdAt"].as_i64().unwrap() > 0);
        assert_eq!(created["createdAt"], created["updatedAt"]);
        // Give the fixture a known past time without relying on clock resolution or sleeps.
        repo.connect()?
            .execute("UPDATE notes SET created_at=1000, updated_at=1000", [])?;
        let patch = |before: &str, after: &str| {
            format!("*** Begin Patch\n@@\n-{before}\n+{after}\n*** End Patch")
        };
        repo.edit(id, 1, &patch("first", "second"))?;
        let edited = read()?;
        assert_eq!(edited["createdAt"], 1000);
        assert!(edited["updatedAt"].as_i64().unwrap() > 1000);
        assert_eq!(repo.edit(id, 2, &patch("second", "second"))?["revision"], 2);
        assert!(
            repo.edit(id, 1, &patch("second", "second"))
                .unwrap_err()
                .is::<crate::library::Conflict>()
        );
        assert!(repo.edit(id, 2, &patch("missing", "third")).is_err());
        assert_eq!(
            Repository::open(dir.path(), &url::Url::parse("https://example.com/mcp")?)
                .await?
                .0
                .for_user(1)?
                .read(id, 1, 1)?,
            edited
        );
        Ok(())
    }
}

#[tokio::test]
async fn personal_workspace_provisioning() -> Result<()> {
    fs::create_dir_all("tmp")?;
    let dir = tempfile::tempdir_in("tmp")?;
    let url = url::Url::parse("https://example.com/mcp")?;
    let repo = Repository::open(dir.path(), &url).await?.0;
    let db = repo.connect()?;
    db.execute("INSERT INTO users(username) VALUES('alice')", [])?;
    assert_eq!(db.query_row("SELECT count(*) FROM workspaces w JOIN memberships m ON m.workspace_id=w.id AND m.user_id=w.personal_owner WHERE role='admin' AND name='Personal'",[],|r|r.get::<_,i64>(0))?,2);
    assert_eq!(
        db.query_row(
            "SELECT slug FROM workspaces WHERE personal_owner=2",
            [],
            |r| r.get::<_, String>(0)
        )?,
        "personal-2"
    );
    db.execute(
        "UPDATE workspaces SET slug='alice' WHERE personal_owner=2",
        [],
    )?;
    for sql in [
        "INSERT INTO memberships VALUES(2,1,'viewer')",
        "DELETE FROM memberships WHERE workspace_id=2",
        "UPDATE memberships SET role='viewer' WHERE workspace_id=2",
        "UPDATE workspaces SET personal_owner=NULL WHERE id=2",
        "UPDATE workspaces SET slug='personal-2' WHERE id=1",
    ] {
        assert!(db.execute(sql, []).is_err(), "{sql}");
    }
    drop(db);
    Repository::open(dir.path(), &url).await?;
    Ok(())
}

#[tokio::test]
async fn workspace_cutover_retries_and_preserves_deleted_ids() -> Result<()> {
    fs::create_dir_all("tmp")?;
    let dir = tempfile::tempdir_in("tmp")?;
    let url = url::Url::parse("https://example.com/mcp")?;
    let db = Connection::open(dir.path().join("mimepad.sqlite3"))?;
    db.execute_batch(include_str!("schema.sql"))?;
    db.execute_batch("CREATE TABLE workspaces(blocker TEXT)")?;
    assert!(Repository::open(dir.path(), &url).await.is_err());
    assert_eq!(
        db.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))?,
        9
    );
    db.execute_batch("DROP TABLE workspaces;
        INSERT INTO users(username) VALUES('alice');
        INSERT INTO folders(user_id,name) VALUES(2,'notes'),(2,'empty');
        INSERT INTO notes(id,user_id,folder,title,content) VALUES(81,2,'notes','old','gone');
        DELETE FROM notes WHERE id=81;
        INSERT INTO trash(id,user_id,folder,color,is_folder,deleted_at) VALUES(3,2,'gone','teal',1,unixepoch()),(91,2,'old','blue',0,unixepoch());
        DELETE FROM trash WHERE id=91;
        INSERT INTO notes(id,user_id,title,content,trash_id) VALUES(32,2,'A','![old](https://example.com/api/attachments/1)',3),(33,2,'B','two',3);
        INSERT INTO drawings(id,user_id,folder,title,scene,revision,starred) VALUES(11,2,'notes','board','{}',4,1);
        INSERT INTO attachments(user_id,digest,mime_type,bytes) VALUES(2,X'00','image/png',X'12');
        INSERT INTO drawing_attachments VALUES(2,11,'a',1);")?;
    let repo = Repository::open(dir.path(), &url).await?.0;
    let alice = repo.for_user(2)?;
    assert!(
        db.prepare(
            "SELECT 1 FROM note_attachments WHERE note_id=32 AND attachment_id=1 AND workspace_id=2"
        )?
        .exists([])?
    );
    assert_eq!(alice.folders("")?, ["empty", "notes"]);
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM trash WHERE id>91 AND workspace_id=2",
            [],
            |r| r.get::<_, i64>(0)
        )?,
        2
    );
    assert_eq!(
        db.query_row(
            "SELECT count(DISTINCT identity) FROM trash WHERE workspace_id=2",
            [],
            |r| r.get::<_, i64>(0)
        )?,
        1
    );
    assert_eq!(alice.create("notes", None, "new")?["note_id"], 82);
    assert_eq!(db.query_row("SELECT revision FROM drawings JOIN drawing_attachments a ON a.drawing_id=drawings.id AND a.workspace_id=drawings.workspace_id WHERE starred AND a.workspace_id=2",[],|r|r.get::<_,i64>(0))?,4);
    db.execute(
        "DELETE FROM migrations WHERE migration='2026_12_20_000002_workspaces'",
        [],
    )?;
    assert!(Repository::open(dir.path(), &url).await.is_err());
    Ok(())
}
