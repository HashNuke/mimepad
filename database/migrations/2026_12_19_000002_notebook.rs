use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    for sql in [
        "ALTER TABLE users ADD COLUMN time_zone TEXT",
        "ALTER TABLE folders ADD COLUMN color TEXT NOT NULL DEFAULT 'slate'
          CHECK(color IN ('violet','orange','teal','blue','rose','slate'))",
        "CREATE TABLE browser_sessions (
            hash TEXT PRIMARY KEY NOT NULL,
            user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
            expires INTEGER NOT NULL
        ) WITHOUT ROWID",
        "CREATE INDEX sessions_expiry ON browser_sessions(expires)",
        "CREATE TRIGGER revoke_sessions AFTER UPDATE OF password_hash ON users
          BEGIN DELETE FROM browser_sessions WHERE user_id=NEW.id; END",
        "CREATE TABLE trash (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            user_id INTEGER NOT NULL REFERENCES users(id),
            folder TEXT NOT NULL, color TEXT NOT NULL,
            is_folder INTEGER NOT NULL CHECK(is_folder IN (0,1)),
            deleted_at INTEGER NOT NULL,
            UNIQUE(user_id,id)
        )",
        "CREATE INDEX trash_expiry ON trash(deleted_at)",
        // Trashed documents use the group's original folder name. Active documents
        // retain a real folder foreign key, even when the name is reused.
        "CREATE TABLE notebook_notes (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            user_id INTEGER NOT NULL REFERENCES users(id),
            folder TEXT, title TEXT NOT NULL, content TEXT NOT NULL,
            created_at INTEGER NOT NULL DEFAULT (CAST(round(unixepoch('subsec')*1000) AS INTEGER)),
            updated_at INTEGER NOT NULL DEFAULT (CAST(round(unixepoch('subsec')*1000) AS INTEGER)),
            revision INTEGER NOT NULL DEFAULT 1,
            starred INTEGER NOT NULL DEFAULT 0,
            auto_title INTEGER NOT NULL DEFAULT 0,
            trash_id INTEGER,
            CHECK((folder IS NULL) != (trash_id IS NULL)),
            UNIQUE(user_id,id),
            FOREIGN KEY(user_id,folder) REFERENCES folders(user_id,name) ON UPDATE CASCADE,
            FOREIGN KEY(user_id,trash_id) REFERENCES trash(user_id,id) ON DELETE CASCADE
        )",
        "INSERT INTO notebook_notes(id,user_id,folder,title,content,created_at,updated_at)
         SELECT id,user_id,folder,title,content,created_at,updated_at FROM notes",
        "DROP TABLE notes",
        "ALTER TABLE notebook_notes RENAME TO notes",
        "CREATE INDEX notes_by_folder ON notes(user_id,folder)",
        "CREATE INDEX notes_in_trash ON notes(user_id,trash_id)",
        "CREATE TABLE drawings (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            user_id INTEGER NOT NULL REFERENCES users(id),
            folder TEXT, title TEXT NOT NULL,
            scene TEXT NOT NULL CHECK(json_valid(scene)),
            created_at INTEGER NOT NULL DEFAULT (CAST(round(unixepoch('subsec')*1000) AS INTEGER)),
            updated_at INTEGER NOT NULL DEFAULT (CAST(round(unixepoch('subsec')*1000) AS INTEGER)),
            revision INTEGER NOT NULL DEFAULT 1,
            starred INTEGER NOT NULL DEFAULT 0,
            trash_id INTEGER,
            CHECK((folder IS NULL) != (trash_id IS NULL)),
            UNIQUE(user_id,id),
            FOREIGN KEY(user_id,folder) REFERENCES folders(user_id,name) ON UPDATE CASCADE,
            FOREIGN KEY(user_id,trash_id) REFERENCES trash(user_id,id) ON DELETE CASCADE
        )",
        "CREATE INDEX drawings_by_folder ON drawings(user_id,folder)",
        "CREATE INDEX drawings_in_trash ON drawings(user_id,trash_id)",
        "CREATE TABLE attachments (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            user_id INTEGER NOT NULL REFERENCES users(id),
            digest BLOB NOT NULL, mime_type TEXT NOT NULL, bytes BLOB NOT NULL,
            created_at INTEGER NOT NULL DEFAULT (unixepoch()),
            unused_since INTEGER DEFAULT (unixepoch()),
            UNIQUE(user_id,digest), UNIQUE(user_id,id)
        )",
        "CREATE TABLE note_attachments (
            user_id INTEGER NOT NULL, note_id INTEGER NOT NULL, attachment_id INTEGER NOT NULL,
            PRIMARY KEY(note_id,attachment_id),
            FOREIGN KEY(user_id,note_id) REFERENCES notes(user_id,id) ON DELETE CASCADE,
            FOREIGN KEY(user_id,attachment_id) REFERENCES attachments(user_id,id)
        ) WITHOUT ROWID",
        "CREATE TABLE drawing_attachments (
            user_id INTEGER NOT NULL, drawing_id INTEGER NOT NULL,
            file_id TEXT NOT NULL, attachment_id INTEGER NOT NULL,
            PRIMARY KEY(drawing_id,file_id),
            FOREIGN KEY(user_id,drawing_id) REFERENCES drawings(user_id,id) ON DELETE CASCADE,
            FOREIGN KEY(user_id,attachment_id) REFERENCES attachments(user_id,id)
        ) WITHOUT ROWID",
        "CREATE INDEX note_image_refs ON note_attachments(user_id,attachment_id)",
        "CREATE INDEX drawing_image_refs ON drawing_attachments(user_id,attachment_id)",
        "PRAGMA user_version=9",
    ] {
        tx.query(sql).statement().await?;
    }
    Ok(())
}
