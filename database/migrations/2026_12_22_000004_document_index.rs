use laravel::db::Transaction;

// IDs are database-generated positive global keys in each table. Opposite
// signs keep notes and drawings distinct without changing their public IDs.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    for sql in [
        "CREATE VIRTUAL TABLE document_grams USING fts5(grams,content='',contentless_delete=1,
          tokenize='trigram case_sensitive 1',detail=none)",
        "CREATE TABLE document_index(key INTEGER PRIMARY KEY, workspace_id INTEGER NOT NULL, folded TEXT)",
        "CREATE INDEX pending_text ON document_index(workspace_id,key) WHERE folded IS NULL",
        "CREATE VIEW normalized_text(key,workspace_id,title,body) AS SELECT NULL,NULL,NULL,NULL WHERE 0",
        "CREATE TRIGGER index_text INSTEAD OF INSERT ON normalized_text BEGIN
          INSERT INTO document_grams(rowid,grams) VALUES(NEW.key,NEW.title||char(10)||NEW.body);
          INSERT INTO document_index VALUES(NEW.key,NEW.workspace_id,NEW.title)
           ON CONFLICT(key) DO UPDATE SET folded=excluded.folded;
        END",
        // SQLite lower() is exact for ASCII. Unicode inputs are completed
        // by the repository using the same Rust conversion as search.
        "CREATE TRIGGER ascii_note AFTER INSERT ON document_index WHEN NEW.key>0 AND NEW.folded IS NULL
          BEGIN INSERT INTO normalized_text SELECT NEW.key,NEW.workspace_id,lower(title),lower(content) FROM notes
            WHERE id=NEW.key AND length(title)=length(CAST(title AS BLOB)) AND length(content)=length(CAST(content AS BLOB)); END",
        "CREATE TRIGGER ascii_drawing AFTER INSERT ON document_index WHEN NEW.key<0 AND NEW.folded IS NULL
          BEGIN INSERT INTO normalized_text SELECT NEW.key,NEW.workspace_id,lower(title),'' FROM drawings
            WHERE id=-NEW.key AND length(title)=length(CAST(title AS BLOB)); END",
        "CREATE TRIGGER index_note_insert AFTER INSERT ON notes WHEN NEW.trash_id IS NULL
          BEGIN INSERT INTO document_index VALUES(NEW.id,NEW.workspace_id,NULL); END",
        "CREATE TRIGGER index_drawing_insert AFTER INSERT ON drawings WHEN NEW.trash_id IS NULL
          BEGIN INSERT INTO document_index VALUES(-NEW.id,NEW.workspace_id,NULL); END",
        "CREATE TRIGGER index_note_update AFTER UPDATE OF title,content,trash_id ON notes
          BEGIN DELETE FROM document_grams WHERE rowid=OLD.id;
          DELETE FROM document_index WHERE key=OLD.id;
          INSERT INTO document_index SELECT NEW.id,NEW.workspace_id,NULL WHERE NEW.trash_id IS NULL; END",
        "CREATE TRIGGER index_drawing_update AFTER UPDATE OF title,trash_id ON drawings
          BEGIN DELETE FROM document_grams WHERE rowid=-OLD.id;
          DELETE FROM document_index WHERE key=-OLD.id;
          INSERT INTO document_index SELECT -NEW.id,NEW.workspace_id,NULL WHERE NEW.trash_id IS NULL; END",
        "CREATE TRIGGER index_note_delete AFTER DELETE ON notes WHEN OLD.trash_id IS NULL
          BEGIN DELETE FROM document_grams WHERE rowid=OLD.id; DELETE FROM document_index WHERE key=OLD.id; END",
        "CREATE TRIGGER index_drawing_delete AFTER DELETE ON drawings WHEN OLD.trash_id IS NULL
          BEGIN DELETE FROM document_grams WHERE rowid=-OLD.id; DELETE FROM document_index WHERE key=-OLD.id; END",
    ] { tx.query(sql).statement().await?; }
    for (sign,sql) in [
        (1,"SELECT id,workspace_id,title,content FROM notes WHERE id>? AND trash_id IS NULL ORDER BY id LIMIT 32"),
        (-1,"SELECT id,workspace_id,title,'' FROM drawings WHERE id>? AND trash_id IS NULL ORDER BY id LIMIT 32"),
    ] {
        let mut after=0_i64;
        loop {
            let rows=tx.query(sql).bind(after).select_as::<(i64,i64,String,String)>().await?;
            if rows.is_empty(){break;}
            for (id,workspace,title,body) in rows {
                after=id;
                let key=sign*id;
                tx.query("INSERT INTO normalized_text VALUES(?,?,?,?)")
                 .bind(key).bind(workspace).bind(title.to_lowercase().replace('\0',"\n")).bind(body.to_lowercase().replace('\0',"\n")).statement().await?;
            }
        }
    }
    Ok(())
}
