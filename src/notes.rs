use anyhow::{Context, Result, ensure};
use cap_fs_ext::{DirExt, FollowSymlinks, OpenOptionsFollowExt};
use cap_std::{
    ambient_authority,
    fs::{Dir, OpenOptions},
};
use rusqlite::{Connection, OpenFlags, OptionalExtension, TransactionBehavior, params};
use serde_json::{Value, json};
use std::{
    fs,
    io::Read,
    os::unix::fs::OpenOptionsExt as _,
    path::{Path, PathBuf},
    time::Duration,
};

pub struct Repository {
    path: PathBuf,
}

pub fn validate_path(path: &str) -> Result<()> {
    ensure!(
        path.split('/')
            .all(|part| !part.is_empty() && !part.starts_with('.') && !part.contains('\0')),
        "expected a visible relative path without dot components"
    );
    Ok(())
}

pub fn validate_folder(name: &str) -> Result<()> {
    validate_path(name)?;
    ensure!(!name.contains('/'), "folder must be a single name");
    Ok(())
}
fn check_id(folder: &str, path: &str) -> Result<()> {
    validate_folder(folder)?;
    validate_path(path)
}

fn load(db: &Connection, folder: &str, path: &str) -> Result<(String, i64, i64)> {
    db.query_row(
        "SELECT content, created_at, updated_at FROM notes WHERE folder=? AND path=?",
        params![folder, path],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    )
    .optional()?
    .context("note does not exist")
}

// Import visible legacy folder trees once, within the schema transaction.
fn import(db: &Connection, root: &Path) -> Result<()> {
    let dir = Dir::open_ambient_dir(root, ambient_authority())?;
    for entry in dir.entries()? {
        let entry = entry?;
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        if !name.starts_with('.') && entry.file_type()?.is_dir() {
            db.execute("INSERT INTO folders(name) VALUES (?)", [&name])?;
        }
    }
    for entry in ignore::WalkBuilder::new(root)
        .parents(false)
        .follow_links(false)
        .build()
    {
        let entry = entry?;
        if !entry.file_type().is_some_and(|t| t.is_file()) {
            continue;
        }
        let relative = entry.path().strip_prefix(root)?;
        let Some((folder, path)) = relative.to_str().and_then(|s| s.split_once('/')) else {
            continue;
        };
        if check_id(folder, path).is_err() {
            continue;
        }
        let mut parent = dir.open_dir_nofollow(folder)?;
        let mut parts = path.split('/');
        let leaf = parts.next_back().unwrap();
        for part in parts {
            parent = parent.open_dir_nofollow(part)?;
        }
        let mut file = parent.open_with(
            leaf,
            OpenOptions::new().read(true).follow(FollowSymlinks::No),
        )?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        if !bytes.contains(&0)
            && let Ok(text) = std::str::from_utf8(&bytes)
        {
            db.execute(
                "INSERT INTO notes(folder,path,content) VALUES(?,?,?)",
                params![folder, path, text],
            )?;
        }
    }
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
            import(&tx, &root)?;
            tx.execute_batch("PRAGMA application_id=1296649537; PRAGMA user_version=3;")?;
        } else {
            ensure!(
                (1..=3).contains(&version) && app == 1296649537,
                "unrecognized Mimepad database version"
            );
            if version == 1 {
                tx.execute_batch(include_str!("migrate_v1_to_v2.sql"))?;
            }
            if version <= 2 {
                tx.execute_batch(
                    "ALTER TABLE notes RENAME COLUMN edited_at TO updated_at;
                                  PRAGMA user_version=3;",
                )?;
            }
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

    pub fn read(&self, folder: &str, path: &str, offset: usize, limit: usize) -> Result<Value> {
        ensure!(offset > 0 && limit > 0, "offset and limit must be positive");
        check_id(folder, path)?;
        let (source, created_at, updated_at) = load(&self.connect()?, folder, path)?;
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
            json!({"folder":folder,"notePath":path,"content":content,"totalLines":total,"createdAt":created_at,"updatedAt":updated_at,
            "startLine":end.map(|_| offset),"endLine":end}),
        )
    }

    pub fn create(&self, folder: &str, path: &str, content: &str) -> Result<Value> {
        check_id(folder, path)?;
        let mut db = self.connect()?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute("INSERT OR IGNORE INTO folders(name) VALUES(?)", [folder])?;
        let n=tx.execute("INSERT INTO notes(folder,path,content) VALUES(?,?,?) ON CONFLICT(folder,path) DO NOTHING", params![folder,path,content])?;
        ensure!(n == 1, "already_exists: {path}");
        tx.commit()?;
        Ok(json!({"folder":folder,"notePath":path}))
    }

    pub fn edit(&self, folder: &str, patch: &str) -> Result<Value> {
        let (path, hunks) = crate::patch::parse(patch)?;
        check_id(folder, path)?;
        let mut db = self.connect()?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let (source, _, _) = load(&tx, folder, path)?;
        let updated = crate::patch::apply(&source, &hunks)?;
        tx.execute(
            "UPDATE notes SET content=?1,
             updated_at=max(updated_at, CAST(round(unixepoch('subsec') * 1000) AS INTEGER))
             WHERE folder=?2 AND path=?3 AND content<>?1",
            params![updated, folder, path],
        )?;
        tx.commit()?;
        Ok(json!({"folder":folder,"notePath":path,"hunksApplied":hunks.len()}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrate_and_track_note_timestamps() -> Result<()> {
        let scratch = Path::new(env!("CARGO_MANIFEST_DIR")).join("tmp");
        fs::create_dir_all(&scratch)?;
        let dir = tempfile::tempdir_in(scratch)?;
        let old = Connection::open(dir.path().join("mimepad.sqlite3"))?;
        old.execute_batch(
            "CREATE TABLE folders(name TEXT PRIMARY KEY NOT NULL) WITHOUT ROWID;
            CREATE TABLE notes(folder TEXT NOT NULL REFERENCES folders(name), path TEXT NOT NULL,
            content TEXT NOT NULL, PRIMARY KEY(folder,path)) WITHOUT ROWID;
            INSERT INTO folders VALUES('work');
            INSERT INTO notes VALUES('work','a','first');
            PRAGMA application_id=1296649537; PRAGMA user_version=1;",
        )?;
        let repo = Repository::open(dir.path())?;
        let read = || repo.read("work", "a", 1, 1);
        let migrated = read()?;
        assert_eq!(migrated["content"], "1\tfirst\n");
        assert!(migrated["createdAt"].as_i64().unwrap() > 0);
        assert_eq!(migrated["createdAt"], migrated["updatedAt"]);
        assert_eq!(
            old.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))?,
            3
        );
        // Give the fixture a known past time without relying on clock resolution or sleeps.
        old.execute("UPDATE notes SET created_at=1000, updated_at=1000", [])?;
        let patch = |before: &str, after: &str| {
            format!("*** Begin Patch\n*** Update File: a\n@@\n-{before}\n+{after}\n*** End Patch")
        };
        repo.edit("work", &patch("first", "second"))?;
        let edited = read()?;
        assert_eq!(edited["createdAt"], 1000);
        assert!(edited["updatedAt"].as_i64().unwrap() > 1000);
        repo.edit("work", &patch("second", "second"))?;
        assert!(repo.edit("work", &patch("missing", "third")).is_err());
        assert_eq!(
            Repository::open(dir.path())?.read("work", "a", 1, 1)?,
            edited
        );
        Ok(())
    }
}
