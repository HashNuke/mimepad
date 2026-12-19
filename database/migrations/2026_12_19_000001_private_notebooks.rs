use laravel::db::Transaction;

// Laravel wraps this entire cutover and its history entry in one transaction.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    for sql in [
        "CREATE TABLE users (
            id INTEGER PRIMARY KEY,
            username TEXT UNIQUE NOT NULL,
            password_hash TEXT
        )",
        "INSERT INTO users(id,username) VALUES(1,'owner')",
        "CREATE TABLE private_folders (
            user_id INTEGER NOT NULL REFERENCES users(id),
            name TEXT NOT NULL,
            PRIMARY KEY(user_id,name)
        ) WITHOUT ROWID",
        "INSERT INTO private_folders SELECT 1,name FROM folders",
        "CREATE TABLE private_notes (
            id INTEGER PRIMARY KEY,
            user_id INTEGER NOT NULL,
            folder TEXT NOT NULL,
            title TEXT NOT NULL,
            content TEXT NOT NULL,
            created_at INTEGER NOT NULL DEFAULT (CAST(round(unixepoch('subsec') * 1000) AS INTEGER)),
            updated_at INTEGER NOT NULL DEFAULT (CAST(round(unixepoch('subsec') * 1000) AS INTEGER)),
            FOREIGN KEY(user_id,folder) REFERENCES private_folders(user_id,name)
        )",
        "INSERT INTO private_notes SELECT id,1,folder,title,content,created_at,updated_at FROM notes",
        "DROP TABLE notes",
        "DROP TABLE folders",
        "ALTER TABLE private_folders RENAME TO folders",
        "ALTER TABLE private_notes RENAME TO notes",
        "CREATE INDEX notes_by_folder ON notes(user_id,folder)",
        "CREATE TABLE private_grants (
            id INTEGER PRIMARY KEY,
            user_id INTEGER NOT NULL REFERENCES users(id),
            client TEXT NOT NULL, resource TEXT NOT NULL, redirect TEXT NOT NULL,
            scope TEXT NOT NULL DEFAULT 'notes', challenge TEXT NOT NULL,
            code_hash TEXT NOT NULL UNIQUE, code_exp INTEGER NOT NULL,
            exchanged INTEGER NOT NULL DEFAULT 0
        )",
        "INSERT INTO private_grants
            SELECT id,1,client,resource,redirect,scope,challenge,code_hash,code_exp,exchanged FROM oauth_grants",
        "CREATE TABLE private_tokens (
            hash TEXT PRIMARY KEY NOT NULL,
            grant_id INTEGER NOT NULL REFERENCES private_grants(id) ON DELETE CASCADE,
            kind TEXT NOT NULL CHECK(kind IN ('access','refresh')),
            expires INTEGER NOT NULL,
            used INTEGER NOT NULL DEFAULT 0
        ) WITHOUT ROWID",
        "INSERT INTO private_tokens SELECT hash,grant_id,kind,expires,used FROM oauth_tokens",
        "DROP TABLE oauth_tokens",
        "DROP TABLE oauth_grants",
        "ALTER TABLE private_grants RENAME TO oauth_grants",
        "ALTER TABLE private_tokens RENAME TO oauth_tokens",
        "CREATE INDEX tokens_by_grant ON oauth_tokens(grant_id)",
        "CREATE INDEX grants_by_user ON oauth_grants(user_id)",
        "PRAGMA user_version=8",
    ] {
        tx.query(sql).statement().await?;
    }
    Ok(())
}
