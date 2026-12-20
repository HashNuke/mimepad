//! Grant checks and folder visibility share the document transaction snapshot.
use crate::storage::Session;
mod repository;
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
        let rows = repository::workspaces(&db, access)?
            .into_iter()
            .map(|(id, name, slug)| json!({"workspace_id":id,"name":name,"slug":slug}))
            .collect::<Vec<_>>();
        Ok(json!({"workspaces":rows}))
    }
}

impl Notebook {
    pub(crate) fn restrict(&self, db: &Session) -> Result<(String, String)> {
        let (membership, restriction) = if let Some(access) = &self.access {
            ensure!(access.user_id == self.actor, Denied);
            let scope = repository::role(db, access, self.workspace_id)?.ok_or(Denied)?;
            ((scope.role, scope.slug), scope.restriction)
        } else {
            (
                crate::spaces::access(db, self.actor, self.workspace_id)?,
                None,
            )
        };
        repository::install(db, restriction)?;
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
            Self::unrestricted(db)? || repository::visible(db, self.workspace_id, None)?,
            Denied
        );
        Ok(())
    }
    pub(crate) fn unrestricted(db: &Session) -> Result<bool> {
        Ok(repository::unrestricted(db)?)
    }
    pub(crate) fn allow_destination(&self, db: &Session, folder: &str) -> Result<()> {
        ensure!(
            Self::unrestricted(db)? || repository::visible(db, self.workspace_id, Some(folder))?,
            Denied
        );
        Ok(())
    }
}

#[cfg(test)]
#[tokio::test]
async fn workspace_projection_is_scoped_to_the_current_grant() -> Result<()> {
    std::fs::create_dir_all("tmp")?;
    let dir = tempfile::tempdir_in("tmp")?;
    let repo = Repository::open(dir.path(), &url::Url::parse("https://example.com/mcp")?)
        .await?
        .0;
    let db = repo.connect()?;
    let external = ToolAccess {
        user_id: 1,
        connection_id: None,
    };
    let revoked = ToolAccess {
        user_id: 1,
        connection_id: Some("missing".into()),
    };
    assert_eq!(repository::workspaces(&db, &external)?.len(), 1);
    assert!(repository::workspaces(&db, &revoked)?.is_empty());
    assert!(repository::role(&db, &revoked, 1)?.is_none());
    Ok(())
}
