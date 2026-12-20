//! Grant checks and folder visibility share the document transaction snapshot.
use crate::storage::Session;
use crate::storage::bind;
use crate::{
    auth::ToolAccess,
    library::policy::{Denied, Permission},
    notes::{Notebook, Repository},
};
use anyhow::{Result, ensure};

use serde_json::{Value, json};

impl Repository {
    pub fn tool_notebook(&self, access: &ToolAccess, workspace: i64) -> Notebook {
        let mut notebook = self.workspace(access.user_id, workspace);
        notebook.access = Some(access.clone());
        notebook
    }

    pub fn discovery(&self, access: &ToolAccess) -> Result<Value> {
        let db = self.connect()?;
        let rows = db
            .all::<(i64, String, String)>(
                "SELECT workspace_id,name,slug FROM permitted_workspaces
          WHERE user_id=?1 AND connection_id=?2
          UNION ALL SELECT id,name,slug FROM workspaces WHERE ?2 IS NULL AND personal_owner=?1
          ORDER BY 1",
                bind![access.user_id, access.connection_id],
            )?
            .into_iter()
            .map(|(id, name, slug)| json!({"workspace_id":id,"name":name,"slug":slug}))
            .collect::<Vec<_>>();
        Ok(json!({"workspaces":rows}))
    }
}

impl Notebook {
    pub(crate) fn restrict(&self, db: &Session) -> Result<(String, String)> {
        let mut restriction = None;
        let membership = if let Some(access) = &self.access {
            if let Some(id) = &access.connection_id {
                let (grant, all, role, slug): (i64, bool, String, String) = db
                    .optional(
                        "SELECT grant_id,all_folders,role,slug FROM permitted_workspaces
                WHERE user_id=? AND workspace_id=? AND connection_id=?",
                        bind![self.actor, self.workspace_id, id],
                    )?
                    .ok_or(Denied)?;
                if !all {
                    restriction = Some(grant);
                }
                (role, slug)
            } else {
                db.optional("SELECT role,slug FROM workspaces w JOIN memberships m ON m.workspace_id=w.id AND m.user_id=w.personal_owner WHERE w.id=? AND w.personal_owner=?",bind![self.workspace_id,self.actor])?.ok_or(Denied)?
            }
        } else {
            crate::spaces::access(db, self.actor, self.workspace_id)?
        };
        // Every operation uses a new connection. The view tracks folders created in this transaction too.
        db.batch(
            "CREATE TEMP TABLE folder_limit(grant_id INTEGER PRIMARY KEY);
        CREATE TEMP VIEW visible_folders AS SELECT f.* FROM main.folders f
          WHERE NOT EXISTS(SELECT 1 FROM folder_limit)
          OR EXISTS(SELECT 1 FROM grant_folders s JOIN folder_limit l USING(grant_id)
                    WHERE s.workspace_id=f.workspace_id AND s.identity=f.identity)",
        )?;
        if let Some(id) = restriction {
            db.execute("INSERT INTO folder_limit VALUES(?)", bind![id])?;
        }
        Ok(membership)
    }

    pub(crate) fn tool_read(&self) -> Result<(Session, String)> {
        let db = self.connect()?.transaction()?;
        let (_, address) = self.authorize(&db, Permission::Read)?;
        Ok((db, address))
    }

    pub(crate) fn check_upload(&self) -> Result<()> {
        let db = self.connect()?.transaction()?;
        self.authorize(&db, Permission::Edit)?;
        self.upload_destination(&db)
    }
    pub fn upload_destination(&self, db: &Session) -> Result<()> {
        ensure!(
            Self::unrestricted(db)?
                || db.exists(
                    "SELECT 1 FROM visible_folders WHERE workspace_id=?",
                    bind![self.workspace_id]
                )?,
            Denied
        );
        Ok(())
    }

    pub(crate) fn unrestricted(db: &Session) -> Result<bool> {
        Ok(!db.exists("SELECT 1 FROM folder_limit", [])?)
    }

    pub(crate) fn allow_destination(&self, db: &Session, folder: &str) -> Result<()> {
        ensure!(
            Self::unrestricted(db)?
                || db.exists(
                    "SELECT 1 FROM visible_folders WHERE workspace_id=? AND name=?",
                    bind![self.workspace_id, folder]
                )?,
            Denied
        );
        Ok(())
    }
}
