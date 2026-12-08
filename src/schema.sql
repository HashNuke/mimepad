PRAGMA application_id=1296649537;
PRAGMA user_version=6;

CREATE TABLE folders (
    name TEXT PRIMARY KEY NOT NULL
) WITHOUT ROWID;
CREATE TABLE notes (
    id INTEGER PRIMARY KEY,
    folder TEXT NOT NULL REFERENCES folders(name),
    title TEXT NOT NULL,
    content TEXT NOT NULL,
    created_at INTEGER NOT NULL DEFAULT (CAST(round(unixepoch('subsec') * 1000) AS INTEGER)),
    updated_at INTEGER NOT NULL DEFAULT (CAST(round(unixepoch('subsec') * 1000) AS INTEGER))
);
CREATE INDEX notes_by_folder ON notes(folder);

CREATE TABLE oauth_grants (
    id INTEGER PRIMARY KEY,
    client TEXT NOT NULL,
    resource TEXT NOT NULL,
    redirect TEXT NOT NULL,
    scope TEXT NOT NULL DEFAULT 'notes',
    challenge TEXT NOT NULL,
    code_hash TEXT NOT NULL UNIQUE,
    code_exp INTEGER NOT NULL,
    exchanged INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE oauth_tokens (
    hash TEXT PRIMARY KEY NOT NULL,
    grant_id INTEGER NOT NULL REFERENCES oauth_grants(id) ON DELETE CASCADE,
    kind TEXT NOT NULL CHECK(kind IN ('access','refresh')),
    expires INTEGER NOT NULL,
    used INTEGER NOT NULL DEFAULT 0
) WITHOUT ROWID;
CREATE INDEX tokens_by_grant ON oauth_tokens(grant_id);
