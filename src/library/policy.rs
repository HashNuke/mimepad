use super::Command;
use crate::notes::Notebook;
use anyhow::{Result, ensure};
use rusqlite::Connection;

#[derive(Debug)]
pub struct Denied;
impl std::fmt::Display for Denied {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("unavailable")
    }
}
impl std::error::Error for Denied {}

#[derive(Clone, Copy, PartialEq, PartialOrd)]
pub enum Permission {
    Read,
    Edit,
    Admin,
}

impl Command {
    pub(super) fn permission(&self) -> Permission {
        match self {
            Self::Star { .. } | Self::TimeZone { .. } => Permission::Read,
            Self::Purge { .. } => Permission::Admin,
            _ => Permission::Edit,
        }
    }
}

impl Notebook {
    pub(crate) fn authorize(&self, db: &Connection, required: Permission) -> Result<Permission> {
        self.restrict(db)?;
        let role = crate::spaces::access(db, self.actor, self.workspace_id)?;
        let granted = match role.as_str() {
            "admin" => Permission::Admin,
            "editor" => Permission::Edit,
            "viewer" => Permission::Read,
            _ => return Err(Denied.into()),
        };
        ensure!(granted >= required, Denied);
        Ok(granted)
    }
}
