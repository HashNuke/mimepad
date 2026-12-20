//! Grant checks and folder visibility share the document transaction's snapshot.
use crate::{
    auth::ToolAccess,
    library::policy::{Denied, Permission},
    notes::{Notebook, Repository},
};
use anyhow::{Result, ensure};
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};

impl Repository {
    pub fn tool_notebook(&self, access: &ToolAccess, workspace: i64) -> Notebook {
        let mut notebook = self.workspace(access.user_id, workspace);
        notebook.access = Some(access.clone());
        notebook
    }

    pub fn discovery(&self, access: &ToolAccess) -> Result<Value> {
        let db = self.connect()?;
        let mut q = db.prepare(
            "SELECT workspace_id,name,slug FROM permitted_workspaces
          WHERE user_id=?1 AND connection_id=?2
          UNION ALL SELECT id,name,slug FROM workspaces WHERE ?2 IS NULL AND personal_owner=?1
          ORDER BY 1",
        )?;
        let rows=q.query_map(params![access.user_id,access.connection_id],|r|Ok(json!({
            "workspace_id":r.get::<_,i64>(0)?,"name":r.get::<_,String>(1)?,"slug":r.get::<_,String>(2)?
        })))?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(json!({"workspaces":rows}))
    }
}

impl Notebook {
    pub(crate) fn restrict(&self, db: &Connection) -> Result<()> {
        let mut restriction = None;
        if let Some(access) = &self.access {
            if let Some(id) = &access.connection_id {
                let (grant, all): (i64, bool) = db
                    .query_row(
                        "SELECT grant_id,all_folders FROM permitted_workspaces
                WHERE user_id=? AND workspace_id=? AND connection_id=?",
                        params![self.actor, self.workspace_id, id],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )
                    .optional()?
                    .ok_or(Denied)?;
                if !all {
                    restriction = Some(grant);
                }
            } else {
                ensure!(
                    db.prepare("SELECT 1 FROM workspaces WHERE id=? AND personal_owner=?")?
                        .exists([self.workspace_id, self.actor])?,
                    Denied
                );
            }
        }
        // Every operation uses a new connection. The view tracks folders created in this transaction too.
        db.execute_batch(
            "CREATE TEMP TABLE folder_limit(grant_id INTEGER PRIMARY KEY);
        CREATE TEMP VIEW visible_folders AS SELECT f.* FROM main.folders f
          WHERE NOT EXISTS(SELECT 1 FROM folder_limit)
          OR EXISTS(SELECT 1 FROM grant_folders s JOIN folder_limit l USING(grant_id)
                    WHERE s.workspace_id=f.workspace_id AND s.identity=f.identity)",
        )?;
        if let Some(id) = restriction {
            db.execute("INSERT INTO folder_limit VALUES(?)", [id])?;
        }
        Ok(())
    }

    pub(crate) fn tool_read(&self) -> Result<Connection> {
        let db = self.connect()?;
        db.execute_batch("BEGIN")?;
        self.authorize(&db, Permission::Read)?;
        Ok(db)
    }

    pub(crate) fn check_upload(&self) -> Result<()> {
        let db = self.connect()?;
        db.execute_batch("BEGIN")?;
        self.authorize(&db, Permission::Edit)?;
        self.upload_destination(&db)
    }
    pub fn upload_destination(&self, db: &Connection) -> Result<()> {
        ensure!(
            Self::unrestricted(db)?
                || db
                    .prepare("SELECT 1 FROM visible_folders WHERE workspace_id=?")?
                    .exists([self.workspace_id])?,
            Denied
        );
        Ok(())
    }

    pub(crate) fn unrestricted(db: &Connection) -> Result<bool> {
        Ok(!db.prepare("SELECT 1 FROM folder_limit")?.exists([])?)
    }

    pub(crate) fn allow_destination(&self, db: &Connection, folder: &str) -> Result<()> {
        ensure!(
            Self::unrestricted(db)?
                || db
                    .prepare("SELECT 1 FROM visible_folders WHERE workspace_id=? AND name=?")?
                    .exists(params![self.workspace_id, folder])?,
            Denied
        );
        Ok(())
    }
}
