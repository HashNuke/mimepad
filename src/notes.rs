use crate::storage::Session;
use crate::storage::bind;
use anyhow::{Context, Result, ensure};

use serde_json::{Value, json};
use std::{
    fs,
    os::unix::fs::OpenOptionsExt as _,
    path::{Path, PathBuf},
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
    pub(crate) fn seed_has_data(db: &Session) -> Result<bool> {
        Ok(db.one(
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
        // A writable Laravel connection enables WAL. Validate the original file
        // read-only first so an unsupported database is left byte-for-byte intact.
        let version = {
            let tx = Session::inspect(&path)?.transaction()?;
            let (version, app): (i64, i64) = tx.one(
                "SELECT user_version,application_id FROM pragma_user_version,pragma_application_id",
                [],
            )?;
            if version == 0 && app == 0 {
                ensure!(
                    !tx.exists("SELECT 1 FROM sqlite_schema", [])?,
                    "database already contains an unrecognized schema"
                );
            } else {
                ensure!(
                    matches!(version, 5..=12) && app == 1296649537,
                    "unrecognized MimePad database version"
                );
            }
            if version >= 8 {
                let baseline: i64 = tx.one("SELECT count(*) FROM migrations WHERE migration='2026_12_19_000001_private_notebooks'",[])?;
                ensure!(baseline == 1, "missing migration history");
                let workspaces: bool = tx.one("SELECT EXISTS(SELECT 1 FROM migrations WHERE migration='2026_12_20_000002_workspaces')",[])?;
                ensure!(
                    workspaces == (version >= 10),
                    "inconsistent workspace migration history"
                );
                let migrated:bool=tx.one("SELECT EXISTS(SELECT 1 FROM migrations WHERE migration='2026_12_19_000002_notebook')",[])?;
                ensure!(
                    migrated == (version >= 9),
                    "inconsistent notebook migration history"
                );
            }
            tx.commit()?;
            version
        };
        let db = Session::open(&path)?;
        if version < 7 {
            let tx = db.transaction()?;
            let current: (i64, i64) = tx.one(
                "SELECT user_version,application_id FROM pragma_user_version,pragma_application_id",
                [],
            )?;
            ensure!(
                current == (version, if version == 0 { 0 } else { 1296649537 }),
                "database changed during setup"
            );
            match version {
                0=>{ensure!(!tx.exists("SELECT 1 FROM sqlite_schema",[])?,"database already contains an unrecognized schema");tx.batch(include_str!("schema.sql"))?;}
                5=>tx.batch("ALTER TABLE oauth_grants ADD COLUMN scope TEXT NOT NULL DEFAULT 'notes'; PRAGMA user_version=7;")?,
                6=>tx.batch("UPDATE oauth_grants SET scope='notes agents' WHERE scope='notes coding'; PRAGMA user_version=7;")?,
                _=>unreachable!()
            }
            tx.commit()?;
        }
        let app = crate::app::boot(&path, resource).await?;
        let repo = Self {
            path,
            origin: resource.origin().ascii_serialization(),
            application: app.clone(),
        };
        ensure!(
            db.one::<i64>("PRAGMA user_version", [])? == 12,
            "incomplete migrations"
        );
        ensure!(
            !db.exists("PRAGMA foreign_key_check", [])?,
            "invalid foreign keys"
        );
        let tx = db.write()?;
        // Only a brand-new local database can offer the seed notebook for setup.
        // An empty username is outside the set accepted by every sign-in and creation flow.
        if reserve_legacy_identity
            || (version != 0
                && tx.exists("SELECT 1 FROM users WHERE id=1 AND username=''", [])?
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
            let mut first = i64::MIN;
            loop {
                let rows=tx.all::<(i64,i64,String)>(
                    "SELECT workspace_id,id,content FROM notes WHERE id>=?1 AND instr(content,'/api/')>0 ORDER BY id LIMIT 32",bind![first])?;
                let done = rows.len() < 32 || rows.last().is_some_and(|row| row.1 == i64::MAX);
                for (workspace, id, body) in rows {
                    crate::images::note_refs(&tx, workspace, id, &body, &repo.origin, None)?;
                    first = id.saturating_add(1);
                }
                if done {
                    break;
                }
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
        let workspace_id = self.connect()?.one(
            "SELECT id FROM workspaces WHERE personal_owner=?",
            bind![user_id],
        )?;
        Ok(Notebook {
            access: None,
            db: self.clone(),
            actor: user_id,
            workspace_id,
        })
    }

    pub fn connect(&self) -> Result<Session> {
        Ok(Session::open(&self.path)?)
    }
}

#[laravel::model::model(table = "notes")]
struct Note {
    pub id: i64,
    pub folder: String,
    pub title: String,
    pub content: String,
    pub revision: i64,
    #[column("created_at")]
    pub created_ms: i64,
    #[column("updated_at")]
    pub updated_ms: i64,
}

impl Notebook {
    pub(crate) fn address(&self, db: &Session) -> Result<String> {
        let slug: String = db.one(
            "SELECT slug FROM workspaces WHERE id=?",
            bind![self.workspace_id],
        )?;
        Ok(format!("{}/w/{slug}", self.origin()))
    }

    pub fn origin(&self) -> &str {
        &self.db.origin
    }

    pub(crate) fn connect(&self) -> Result<Session> {
        self.db.connect()
    }

    pub fn create_folder(&self, folder: &str) -> Result<Value> {
        validate_folder(folder)?;
        let db = self.connect()?;
        let tx = db.write()?;
        self.authorize(&tx, crate::library::policy::Permission::Edit)?;
        ensure!(Self::unrestricted(&tx)?, "unavailable");
        let inserted = tx.exists(
            "INSERT INTO folders(workspace_id,name) VALUES(?,?) ON CONFLICT(workspace_id,name) DO NOTHING RETURNING 1",
            bind![self.workspace_id, folder],
        )?;
        tx.commit()?;
        ensure!(inserted, "already_exists: {folder}");
        Ok(json!({"folder": folder}))
    }

    pub fn folders(&self, prefix: &str) -> Result<Vec<String>> {
        let db = self.tool_read()?;
        Ok(db.all("SELECT name FROM visible_folders WHERE workspace_id=?2 AND instr(name,?1)=1 ORDER BY name",bind![prefix,self.workspace_id])?)
    }

    pub fn read(&self, note_id: i64, offset: usize, limit: usize) -> Result<Value> {
        ensure!(offset > 0 && limit > 0, "offset and limit must be positive");
        let Note{folder,content:source,title,created_ms:created_at,updated_ms:updated_at,revision,..} = self
            .tool_read()?
            .optional("SELECT id,folder,content,title,created_at,updated_at,revision FROM notes WHERE id=? AND workspace_id=? AND trash_id IS NULL AND (workspace_id,folder) IN (SELECT workspace_id,name FROM visible_folders)",bind![note_id,self.workspace_id])?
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
        let db = self.connect()?;
        let tx = db.write()?;
        let (_, address) = self.authorize(&tx, crate::library::policy::Permission::Edit)?;
        self.allow_destination(&tx, folder)?;
        tx.execute(
            "INSERT OR IGNORE INTO folders(workspace_id,name) VALUES(?,?)",
            bind![self.workspace_id, folder],
        )?;
        let (note_id, revision): (i64, i64) = tx.one("INSERT INTO notes(workspace_id,folder,title,content) VALUES(?,?,?,?) RETURNING id,revision",bind![
                self.workspace_id,
                folder,
                title.unwrap_or("Untitled"),
                content
            ])?;
        crate::images::note_refs(
            &tx,
            self.workspace_id,
            note_id,
            content,
            self.origin(),
            Some((self, "")),
        )?;
        let url = format!("{address}/notes/{note_id}");
        tx.commit()?;
        Ok(json!({"folder":folder,"note_id":note_id,"revision":revision,"url":url}))
    }

    pub fn edit(&self, note_id: i64, revision: i64, patch: &str) -> Result<Value> {
        let hunks = crate::patch::parse(patch)?;
        let db = self.connect()?;
        let tx = db.write()?;
        let (_, address) = self.authorize(&tx, crate::library::policy::Permission::Edit)?;
        let (source, current): (String, i64) = tx
            .optional("SELECT content,revision FROM notes WHERE id=? AND workspace_id=? AND trash_id IS NULL AND (workspace_id,folder) IN (SELECT workspace_id,name FROM visible_folders)",bind![note_id, self.workspace_id])?
            .context("note does not exist")?;
        if current != revision {
            return Err(crate::library::Conflict.into());
        }
        let updated = crate::patch::apply(&source, &hunks)?;
        let revision =
            crate::library::write_note(self, &tx, note_id, revision, &updated, Some(&source))?;
        let url = format!("{address}/notes/{note_id}");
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
            assert_eq!(db.one::<i64>("PRAGMA user_version", [])?, 12);
            db.rows("SELECT scene, revision, trash_id FROM drawings", [])?;
            db.rows("SELECT revision,auto_title,starred,trash_id FROM notes", [])?;
            db.rows("SELECT digest,bytes FROM attachments", [])?;
            db.rows("SELECT time_zone FROM users", [])?;
        }
        Ok(())
    }

    #[tokio::test]
    async fn retry_v8_cutover_keeps_private_notes() -> Result<()> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tmp");
        fs::create_dir_all(&root)?;
        let dir = tempfile::tempdir_in(root)?;
        let url = url::Url::parse("https://example.com/mcp")?;
        fs::File::create(dir.path().join("mimepad.sqlite3"))?;
        let db = Session::open(dir.path().join("mimepad.sqlite3"))?;
        db.batch(include_str!("schema.sql"))?;
        db.batch("CREATE TABLE attachments(blocker TEXT)")?;
        assert!(Repository::open(dir.path(), &url).await.is_err());
        assert_eq!(db.one::<i64>("PRAGMA user_version", [])?, 8);
        db.batch("DROP TABLE attachments; INSERT INTO users(username) VALUES('alice');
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
            .execute("UPDATE notes SET auto_title=1 WHERE id=?", bind![id])?;
        owner.edit(id, 1, "*** Begin Patch\n@@\n-before\n+after\n*** End Patch")?;
        assert_eq!(owner.read(id, 1, 1)?["title"], "after");
        assert_eq!(
            repo.connect()?
                .one::<i64>("SELECT revision FROM notes WHERE id=?", bind![id])?,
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
        fs::File::create(&path)?;
        let db = Session::open(&path)?;
        db.batch(
            "PRAGMA journal_mode=DELETE; PRAGMA application_id=1296649537; PRAGMA user_version=2;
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
            fs::File::create(dir.path().join("mimepad.sqlite3"))?;
            let db = Session::open(dir.path().join("mimepad.sqlite3"))?;
            db.batch(include_str!("schema.sql"))?;
            db.batch("INSERT INTO folders VALUES('work'),('empty');
                INSERT INTO notes VALUES(42,'work','title','secret',123,456);
                INSERT INTO oauth_grants VALUES(3,'client','resource','redirect','notes coding','challenge','digest',888,1);
                INSERT INTO oauth_tokens VALUES('access-hash',3,'access',999,0),('refresh-hash',3,'refresh',999,0);")?;
            if version == 5 {
                db.batch("ALTER TABLE oauth_grants DROP COLUMN scope")?;
            }
            db.batch(match version {
                5 => "PRAGMA user_version=5",
                6 => "PRAGMA user_version=6",
                _ => "PRAGMA user_version=7",
            })?;
            let database = Repository::open(dir.path(), &url).await?.0;
            let owner = database.for_user(1)?;
            assert_eq!(owner.folders("")?, ["empty", "work"]);
            let note = owner.read(42, 1, 1)?;
            assert_eq!(note["content"], "1\tsecret\n");
            assert_eq!(note["createdAt"], 123);
            assert_eq!(note["updatedAt"], 456);
            assert_eq!(
                db.one::<String>(
                    "SELECT scope FROM oauth_grants WHERE id=3 AND user_id=1",
                    []
                )?,
                match version {
                    5 => "notes",
                    6 => "notes agents",
                    _ => "notes coding",
                }
            );
            assert_eq!(db.one::<i64>("SELECT count(*) FROM oauth_tokens WHERE grant_id=3 AND hash IN ('access-hash','refresh-hash')",[])?,2);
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
            assert_eq!(db.one::<i64>("SELECT count(*) FROM oauth_tokens", [])?, 2);
            crate::password::save(&database, "owner", "new")?;
            assert_eq!(db.one::<i64>("SELECT count(*) FROM oauth_tokens", [])?, 0);
        }
        Ok(())
    }

    #[tokio::test]
    async fn failed_migration_can_retry() -> Result<()> {
        let scratch = Path::new(env!("CARGO_MANIFEST_DIR")).join("tmp");
        fs::create_dir_all(&scratch)?;
        let dir = tempfile::tempdir_in(scratch)?;
        let url = url::Url::parse("https://example.com/mcp")?;
        fs::File::create(dir.path().join("mimepad.sqlite3"))?;
        let db = Session::open(dir.path().join("mimepad.sqlite3"))?;
        db.batch(include_str!("schema.sql"))?;
        db.batch("INSERT INTO folders VALUES('old'); CREATE TABLE private_tokens(blocker TEXT)")?;
        assert!(Repository::open(dir.path(), &url).await.is_err());
        assert_eq!(db.one::<i64>("PRAGMA user_version", [])?, 7);
        assert_eq!(db.one::<i64>("SELECT count(*) FROM migrations", [])?, 0);
        db.batch("DROP TABLE private_tokens")?;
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
    assert_eq!(db.one::<i64>("SELECT count(*) FROM workspaces w JOIN memberships m ON m.workspace_id=w.id AND m.user_id=w.personal_owner WHERE role='admin' AND name='Personal'",[])?,2);
    assert_eq!(
        db.one::<String>("SELECT slug FROM workspaces WHERE personal_owner=2", [])?,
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
    fs::File::create(dir.path().join("mimepad.sqlite3"))?;
    let db = Session::open(dir.path().join("mimepad.sqlite3"))?;
    db.batch(include_str!("schema.sql"))?;
    db.batch("CREATE TABLE workspaces(blocker TEXT)")?;
    assert!(Repository::open(dir.path(), &url).await.is_err());
    assert_eq!(db.one::<i64>("PRAGMA user_version", [])?, 9);
    db.batch("DROP TABLE workspaces;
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
    assert!(db.exists(
        "SELECT 1 FROM note_attachments WHERE note_id=32 AND attachment_id=1 AND workspace_id=2",
        []
    )?);
    assert_eq!(alice.folders("")?, ["empty", "notes"]);
    assert_eq!(
        db.one::<i64>(
            "SELECT count(*) FROM trash WHERE id>91 AND workspace_id=2",
            []
        )?,
        2
    );
    assert_eq!(
        db.one::<i64>(
            "SELECT count(DISTINCT identity) FROM trash WHERE workspace_id=2",
            []
        )?,
        1
    );
    assert_eq!(alice.create("notes", None, "new")?["note_id"], 82);
    assert_eq!(db.one::<i64>("SELECT revision FROM drawings JOIN drawing_attachments a ON a.drawing_id=drawings.id AND a.workspace_id=drawings.workspace_id WHERE starred AND a.workspace_id=2",[])?,4);
    db.execute(
        "DELETE FROM migrations WHERE migration='2026_12_20_000002_workspaces'",
        [],
    )?;
    assert!(Repository::open(dir.path(), &url).await.is_err());
    Ok(())
}
