use crate::notes::Repository;
use anyhow::Result;
use rusqlite::{OptionalExtension, params};

impl Repository {
    pub(super) fn credentials(&self, name: &str) -> Result<Option<(i64, String)>> {
        Ok(self
            .connect()?
            .query_row(
                "SELECT id,password_hash FROM users WHERE username=? AND password_hash IS NOT NULL",
                [name],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?)
    }
    pub(super) fn issue_session(&self, id: i64, encoded: &str, digest: &str) -> Result<bool> {
        let mut db = self.connect()?;
        let tx = db.transaction()?;
        tx.execute(
            "DELETE FROM browser_sessions WHERE expires<=unixepoch()",
            [],
        )?;
        let issued = tx.execute(
            "INSERT INTO browser_sessions(hash,user_id,expires)
 SELECT ?,id,unixepoch()+86400 FROM users WHERE id=? AND password_hash=?",
            params![digest, id, encoded],
        )?;
        tx.commit()?;
        Ok(issued == 1)
    }
    pub(super) fn session(&self, digest: &str) -> Result<Option<(i64, String, Option<String>)>> {
        Ok(self.connect()?.query_row("SELECT users.id,username,time_zone FROM browser_sessions JOIN users ON user_id=users.id WHERE hash=? AND expires>unixepoch()",[digest],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional()?)
    }
    pub(super) fn revoke_session(&self, digest: &str) -> Result<()> {
        self.connect()?
            .execute("DELETE FROM browser_sessions WHERE hash=?", [digest])?;
        Ok(())
    }
}
