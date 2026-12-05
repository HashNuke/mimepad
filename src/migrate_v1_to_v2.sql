ALTER TABLE notes RENAME TO notes_v1;
CREATE TABLE notes (
    folder TEXT NOT NULL REFERENCES folders(name),
    path TEXT NOT NULL,
    content TEXT NOT NULL,
    created_at INTEGER NOT NULL DEFAULT (CAST(round(unixepoch('subsec') * 1000) AS INTEGER)),
    edited_at INTEGER NOT NULL DEFAULT (CAST(round(unixepoch('subsec') * 1000) AS INTEGER)),
    PRIMARY KEY (folder, path)
) WITHOUT ROWID;
INSERT INTO notes(folder, path, content) SELECT folder, path, content FROM notes_v1;
DROP TABLE notes_v1;
