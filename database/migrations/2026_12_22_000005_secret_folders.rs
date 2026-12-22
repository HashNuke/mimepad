use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    for sql in [
        "CREATE TABLE secret_folders (
          number INTEGER PRIMARY KEY AUTOINCREMENT, workspace INTEGER NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
          folder TEXT NOT NULL UNIQUE, salt TEXT NOT NULL, wrapped TEXT NOT NULL, name_box TEXT NOT NULL,
          version INTEGER NOT NULL DEFAULT 1, generation INTEGER NOT NULL DEFAULT 0,
          UNIQUE(workspace,folder))",
        "CREATE TABLE secret_documents (
          id INTEGER NOT NULL, workspace INTEGER NOT NULL, folder TEXT NOT NULL, uid TEXT NOT NULL UNIQUE,
          kind TEXT NOT NULL CHECK(kind IN ('note','drawing')), title TEXT NOT NULL, payload TEXT NOT NULL,
          revision INTEGER NOT NULL DEFAULT 1, deleted INTEGER, PRIMARY KEY(id),
          UNIQUE(workspace,folder,uid),
          FOREIGN KEY(workspace,folder) REFERENCES secret_folders(workspace,folder) ON DELETE CASCADE) WITHOUT ROWID",
        "CREATE INDEX secret_page ON secret_documents(workspace,folder,id DESC) WHERE deleted IS NULL",
        "CREATE INDEX secret_expiry ON secret_documents(deleted) WHERE deleted IS NOT NULL",
        "CREATE TABLE secret_files (
          workspace INTEGER NOT NULL,folder TEXT NOT NULL,uid TEXT NOT NULL,file TEXT NOT NULL,payload TEXT NOT NULL,
          PRIMARY KEY(workspace,folder,uid,file),
          FOREIGN KEY(workspace,folder,uid) REFERENCES secret_documents(workspace,folder,uid) ON DELETE CASCADE) WITHOUT ROWID",
        "CREATE TABLE secret_confirmations (
          digest TEXT PRIMARY KEY, session TEXT NOT NULL REFERENCES browser_sessions(hash) ON DELETE CASCADE,
          folder TEXT NOT NULL REFERENCES secret_folders(folder) ON DELETE CASCADE, expires INTEGER NOT NULL)",
        "PRAGMA user_version=14"
    ] {tx.query(sql).statement().await?;}
    Ok(())
}
