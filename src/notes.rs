use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, OpenFlags, OptionalExtension, TransactionBehavior, params};
use serde_json::{Value, json};
use std::{
    fs,
    os::unix::fs::OpenOptionsExt as _,
    path::{Path, PathBuf},
    time::Duration,
};

pub struct Repository {
    path: PathBuf,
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
    pub fn open(root: &Path) -> Result<Self> {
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
        let repo = Self { path };
        let mut db = repo.connect()?;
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
                version == 7 && app == 1296649537,
                "unrecognized MimePad database version"
            );
        }
        tx.commit()?;
        Ok(repo)
    }

    pub fn connect(&self) -> Result<Connection> {
        let db = Connection::open_with_flags(
            &self.path,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NOFOLLOW,
        )?;
        db.busy_timeout(Duration::from_secs(5))?;
        db.execute_batch("PRAGMA foreign_keys=ON;")?;
        Ok(db)
    }

    pub fn create_folder(&self, folder: &str) -> Result<Value> {
        validate_folder(folder)?;
        let inserted = self.connect()?.execute(
            "INSERT INTO folders(name) VALUES(?) ON CONFLICT(name) DO NOTHING",
            [folder],
        )?;
        ensure!(inserted == 1, "already_exists: {folder}");
        Ok(json!({"folder": folder}))
    }

    pub fn folders(&self, prefix: &str) -> Result<Vec<String>> {
        let db = self.connect()?;
        let mut query =
            db.prepare("SELECT name FROM folders WHERE instr(name,?1)=1 OR ?1='' ORDER BY name")?;
        Ok(query
            .query_map([prefix], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub fn read(&self, note_id: i64, offset: usize, limit: usize) -> Result<Value> {
        ensure!(offset > 0 && limit > 0, "offset and limit must be positive");
        let (folder, source, title, created_at, updated_at) = self
            .connect()?
            .query_row(
                "SELECT folder,content,title,created_at,updated_at FROM notes WHERE id=?",
                [note_id],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, i64>(3)?,
                        r.get::<_, i64>(4)?,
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
            json!({"folder":folder,"note_id":note_id,"title":title,"content":content,"totalLines":total,"createdAt":created_at,"updatedAt":updated_at,
            "startLine":end.map(|_| offset),"endLine":end}),
        )
    }

    pub fn create(&self, folder: &str, title: Option<&str>, content: &str) -> Result<Value> {
        validate_folder(folder)?;
        let mut db = self.connect()?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute("INSERT OR IGNORE INTO folders(name) VALUES(?)", [folder])?;
        let note_id: i64 = tx.query_row(
            "INSERT INTO notes(folder,title,content) VALUES(?,?,?) RETURNING id",
            params![folder, title.unwrap_or("Untitled"), content],
            |r| r.get(0),
        )?;
        tx.commit()?;
        Ok(json!({"folder":folder,"note_id":note_id}))
    }

    pub fn edit(&self, note_id: i64, patch: &str) -> Result<Value> {
        let hunks = crate::patch::parse(patch)?;
        let mut db = self.connect()?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let source: String = tx
            .query_row("SELECT content FROM notes WHERE id=?", [note_id], |r| {
                r.get(0)
            })
            .optional()?
            .context("note does not exist")?;
        let updated = crate::patch::apply(&source, &hunks)?;
        tx.execute(
            "UPDATE notes SET content=?1,
             updated_at=max(updated_at, CAST(round(unixepoch('subsec') * 1000) AS INTEGER))
             WHERE id=?2 AND content<>?1",
            params![updated, note_id],
        )?;
        tx.commit()?;
        Ok(json!({"note_id":note_id,"hunksApplied":hunks.len()}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reject_older_format_without_changing_database() -> Result<()> {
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
        assert!(Repository::open(dir.path()).is_err());
        assert_eq!(fs::read(path)?, before);
        Ok(())
    }

    #[test]
    fn track_note_timestamps() -> Result<()> {
        let scratch = Path::new(env!("CARGO_MANIFEST_DIR")).join("tmp");
        fs::create_dir_all(&scratch)?;
        let dir = tempfile::tempdir_in(scratch)?;
        let repo = Repository::open(dir.path())?;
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
        repo.edit(id, &patch("first", "second"))?;
        let edited = read()?;
        assert_eq!(edited["createdAt"], 1000);
        assert!(edited["updatedAt"].as_i64().unwrap() > 1000);
        repo.edit(id, &patch("second", "second"))?;
        assert!(repo.edit(id, &patch("missing", "third")).is_err());
        assert_eq!(Repository::open(dir.path())?.read(id, 1, 1)?, edited);
        Ok(())
    }
}
