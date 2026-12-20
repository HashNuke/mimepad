use laravel::db::Transaction;

// Existing notebook keys become the IDs of their owners' Personal workspaces.
// Future IDs are allocated independently. Preserve high-water marks even after purges.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    for sql in [
        "CREATE TABLE workspaces (
         id INTEGER PRIMARY KEY AUTOINCREMENT,
         name TEXT NOT NULL CHECK(length(trim(name)) BETWEEN 1 AND 80),
         slug TEXT NOT NULL UNIQUE CHECK(length(slug) BETWEEN 1 AND 63 AND slug NOT GLOB '*[^a-z0-9-]*' AND slug NOT LIKE '-%' AND slug NOT LIKE '%-' AND slug NOT LIKE '%--%'),
         personal_owner INTEGER UNIQUE REFERENCES users(id),
         CHECK(personal_owner IS NULL OR name='Personal')
        )",
        "CREATE TABLE memberships (
         workspace_id INTEGER NOT NULL REFERENCES workspaces(id),
         user_id INTEGER NOT NULL REFERENCES users(id),
         role TEXT NOT NULL CHECK(role IN ('admin','editor','viewer')),
         PRIMARY KEY(workspace_id,user_id)
        ) WITHOUT ROWID",
        "CREATE INDEX by_member ON memberships(user_id,workspace_id)",
        "ALTER TABLE users ADD COLUMN last_workspace INTEGER REFERENCES workspaces(id)",
        "CREATE TABLE retired_slugs(slug TEXT PRIMARY KEY NOT NULL,workspace_id INTEGER NOT NULL REFERENCES workspaces(id))",
        "CREATE TRIGGER reserve_slug BEFORE INSERT ON workspaces
         WHEN EXISTS(SELECT 1 FROM retired_slugs WHERE slug=NEW.slug)
         BEGIN SELECT RAISE(ABORT,'unavailable'); END",
        "CREATE TRIGGER retire_slug BEFORE UPDATE OF slug ON workspaces WHEN NEW.slug<>OLD.slug
         BEGIN
         SELECT RAISE(ABORT,'unavailable') WHERE EXISTS(SELECT 1 FROM retired_slugs WHERE slug=NEW.slug);
         INSERT INTO retired_slugs VALUES(OLD.slug,OLD.id);
         END",
        "CREATE TRIGGER permanent_owner BEFORE UPDATE OF personal_owner ON workspaces
         BEGIN SELECT RAISE(ABORT,'permanent'); END",
        "CREATE TRIGGER personal_admin AFTER INSERT ON workspaces WHEN NEW.personal_owner IS NOT NULL
         BEGIN INSERT INTO memberships VALUES(NEW.id,NEW.personal_owner,'admin'); END",
        "CREATE TRIGGER personal_private BEFORE INSERT ON memberships
         WHEN EXISTS(SELECT 1 FROM workspaces WHERE id=NEW.workspace_id AND personal_owner IS NOT NULL
         AND (personal_owner<>NEW.user_id OR NEW.role<>'admin'))
         BEGIN SELECT RAISE(ABORT,'private'); END",
        "CREATE TRIGGER member_identity BEFORE UPDATE OF user_id,workspace_id ON memberships
         BEGIN SELECT RAISE(ABORT,'immutable'); END",
        "CREATE TRIGGER keep_admin_DELETE BEFORE DELETE ON memberships
         WHEN OLD.role='admin'  AND NOT EXISTS(SELECT 1 FROM memberships WHERE workspace_id=OLD.workspace_id AND user_id<>OLD.user_id AND role='admin')
         BEGIN SELECT RAISE(ABORT,'last admin'); END",
        "CREATE TRIGGER keep_admin_UPDATE BEFORE UPDATE OF role ON memberships
         WHEN OLD.role='admin' AND NEW.role<>'admin' AND NOT EXISTS(SELECT 1 FROM memberships WHERE workspace_id=OLD.workspace_id AND user_id<>OLD.user_id AND role='admin')
         BEGIN SELECT RAISE(ABORT,'last admin'); END",
        "INSERT INTO workspaces(id,name,slug,personal_owner)
         SELECT id,'Personal',CASE n WHEN 1 THEN 'personal' ELSE 'personal-'||n END,id
         FROM (SELECT id,row_number() OVER (ORDER BY id) n FROM users)",
        "CREATE TRIGGER provision_personal AFTER INSERT ON users
         BEGIN
         INSERT INTO workspaces(name,slug,personal_owner)
         WITH RECURSIVE candidates(n,address) AS (
           VALUES(1,'personal') UNION ALL SELECT n+1,'personal-'||(n+1) FROM candidates)
         SELECT 'Personal',address,NEW.id FROM candidates
         WHERE NOT EXISTS(SELECT 1 FROM workspaces WHERE slug=address)
         AND NOT EXISTS(SELECT 1 FROM retired_slugs WHERE slug=address) LIMIT 1;
         END",
        "ALTER TABLE folders RENAME TO legacy_folders",
        "ALTER TABLE trash RENAME TO legacy_trash",
        "ALTER TABLE notes RENAME TO legacy_notes",
        "ALTER TABLE drawings RENAME TO legacy_drawings",
        "ALTER TABLE attachments RENAME TO legacy_attachments",
        "ALTER TABLE note_attachments RENAME TO legacy_note_attachments",
        "ALTER TABLE drawing_attachments RENAME TO legacy_drawing_attachments",
        "CREATE TABLE folders (
                    workspace_id INTEGER NOT NULL REFERENCES workspaces(id),
                    name TEXT NOT NULL, color TEXT NOT NULL DEFAULT 'slate'
                  CHECK(color IN ('violet','orange','teal','blue','rose','slate')),
                    PRIMARY KEY(workspace_id,name)
                ) WITHOUT ROWID",
        "INSERT INTO folders SELECT * FROM legacy_folders",
        "CREATE TABLE trash (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    workspace_id INTEGER NOT NULL REFERENCES workspaces(id),
                    folder TEXT NOT NULL, color TEXT NOT NULL,
                    is_folder INTEGER NOT NULL CHECK(is_folder IN (0,1)),
                    deleted_at INTEGER NOT NULL,
                    UNIQUE(workspace_id,id)
                )",
        "INSERT INTO trash SELECT * FROM legacy_trash",
        "UPDATE sqlite_sequence SET seq=max(seq,coalesce((SELECT seq FROM sqlite_sequence WHERE name='legacy_trash'),0)) WHERE name='trash'",
        "CREATE TABLE notes (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    workspace_id INTEGER NOT NULL REFERENCES workspaces(id),
                    folder TEXT, title TEXT NOT NULL, content TEXT NOT NULL,
                    created_at INTEGER NOT NULL DEFAULT (CAST(round(unixepoch('subsec')*1000) AS INTEGER)),
                    updated_at INTEGER NOT NULL DEFAULT (CAST(round(unixepoch('subsec')*1000) AS INTEGER)),
                    revision INTEGER NOT NULL DEFAULT 1,
                    starred INTEGER NOT NULL DEFAULT 0,
                    auto_title INTEGER NOT NULL DEFAULT 0,
                    trash_id INTEGER,
                    CHECK((folder IS NULL) != (trash_id IS NULL)),
                    UNIQUE(workspace_id,id),
                    FOREIGN KEY(workspace_id,folder) REFERENCES folders(workspace_id,name) ON UPDATE CASCADE,
                    FOREIGN KEY(workspace_id,trash_id) REFERENCES trash(workspace_id,id) ON DELETE CASCADE
                )",
        "INSERT INTO notes SELECT * FROM legacy_notes",
        "UPDATE sqlite_sequence SET seq=max(seq,coalesce((SELECT seq FROM sqlite_sequence WHERE name='legacy_notes'),0)) WHERE name='notes'",
        "CREATE TABLE drawings (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    workspace_id INTEGER NOT NULL REFERENCES workspaces(id),
                    folder TEXT, title TEXT NOT NULL,
                    scene TEXT NOT NULL CHECK(json_valid(scene)),
                    created_at INTEGER NOT NULL DEFAULT (CAST(round(unixepoch('subsec')*1000) AS INTEGER)),
                    updated_at INTEGER NOT NULL DEFAULT (CAST(round(unixepoch('subsec')*1000) AS INTEGER)),
                    revision INTEGER NOT NULL DEFAULT 1,
                    starred INTEGER NOT NULL DEFAULT 0,
                    trash_id INTEGER,
                    CHECK((folder IS NULL) != (trash_id IS NULL)),
                    UNIQUE(workspace_id,id),
                    FOREIGN KEY(workspace_id,folder) REFERENCES folders(workspace_id,name) ON UPDATE CASCADE,
                    FOREIGN KEY(workspace_id,trash_id) REFERENCES trash(workspace_id,id) ON DELETE CASCADE
                )",
        "INSERT INTO drawings SELECT * FROM legacy_drawings",
        "UPDATE sqlite_sequence SET seq=max(seq,coalesce((SELECT seq FROM sqlite_sequence WHERE name='legacy_drawings'),0)) WHERE name='drawings'",
        "CREATE TABLE attachments (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    workspace_id INTEGER NOT NULL REFERENCES workspaces(id),
                    digest BLOB NOT NULL, mime_type TEXT NOT NULL, bytes BLOB NOT NULL,
                    created_at INTEGER NOT NULL DEFAULT (unixepoch()),
                    unused_since INTEGER DEFAULT (unixepoch()),
                    UNIQUE(workspace_id,digest), UNIQUE(workspace_id,id)
                )",
        "INSERT INTO attachments SELECT * FROM legacy_attachments",
        "UPDATE sqlite_sequence SET seq=max(seq,coalesce((SELECT seq FROM sqlite_sequence WHERE name='legacy_attachments'),0)) WHERE name='attachments'",
        "CREATE TABLE note_attachments (
                    workspace_id INTEGER NOT NULL, note_id INTEGER NOT NULL, attachment_id INTEGER NOT NULL,
                    PRIMARY KEY(note_id,attachment_id),
                    FOREIGN KEY(workspace_id,note_id) REFERENCES notes(workspace_id,id) ON DELETE CASCADE,
                    FOREIGN KEY(workspace_id,attachment_id) REFERENCES attachments(workspace_id,id)
                ) WITHOUT ROWID",
        "INSERT INTO note_attachments SELECT * FROM legacy_note_attachments",
        "CREATE TABLE drawing_attachments (
                    workspace_id INTEGER NOT NULL, drawing_id INTEGER NOT NULL,
                    file_id TEXT NOT NULL, attachment_id INTEGER NOT NULL,
                    PRIMARY KEY(drawing_id,file_id),
                    FOREIGN KEY(workspace_id,drawing_id) REFERENCES drawings(workspace_id,id) ON DELETE CASCADE,
                    FOREIGN KEY(workspace_id,attachment_id) REFERENCES attachments(workspace_id,id)
                ) WITHOUT ROWID",
        "INSERT INTO drawing_attachments SELECT * FROM legacy_drawing_attachments",
        "DROP TABLE legacy_drawing_attachments",
        "DROP TABLE legacy_note_attachments",
        "DROP TABLE legacy_attachments",
        "DROP TABLE legacy_drawings",
        "DROP TABLE legacy_notes",
        "DROP TABLE legacy_trash",
        "DROP TABLE legacy_folders",
        "CREATE INDEX trash_expiry ON trash(deleted_at)",
        "CREATE INDEX notes_by_folder ON notes(workspace_id,folder)",
        "CREATE INDEX notes_in_trash ON notes(workspace_id,trash_id)",
        "CREATE INDEX drawings_by_folder ON drawings(workspace_id,folder)",
        "CREATE INDEX drawings_in_trash ON drawings(workspace_id,trash_id)",
        "CREATE INDEX note_image_refs ON note_attachments(workspace_id,attachment_id)",
        "CREATE INDEX drawing_image_refs ON drawing_attachments(workspace_id,attachment_id)",
        "PRAGMA user_version=10",
    ] {
        tx.query(sql).statement().await?;
    }
    Ok(())
}
