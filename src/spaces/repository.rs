use anyhow::{Result, ensure};
use rusqlite::{Connection, params};
use serde_json::{Value, json};
pub(super) struct Store<'a>(pub &'a Connection, pub i64, pub i64);

pub fn limit(db: &mut Connection, user: i64) -> Result<()> {
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    tx.execute(
        "DELETE FROM slug_attempts WHERE attempted<=unixepoch()-60",
        [],
    )?;
    ensure!(tx.execute("INSERT INTO slug_attempts(user_id) SELECT ?1 WHERE (SELECT count(*) FROM slug_attempts WHERE user_id=?1)<30",[user])?==1,"unavailable");
    tx.commit()?;
    Ok(())
}

impl Store<'_> {
    pub fn access(&self) -> Result<(String, bool)> {
        Ok(self.0.query_row("SELECT role,personal_owner IS NOT NULL FROM memberships JOIN workspaces ON workspace_id=id WHERE user_id=? AND workspace_id=?",[self.1,self.2],|r|Ok((r.get(0)?,r.get(1)?)))?)
    }
    pub fn available(&self, slug: &str) -> Result<bool> {
        Ok(self.0.query_row("SELECT NOT EXISTS(SELECT 1 FROM workspaces WHERE slug=?1 UNION ALL SELECT 1 FROM retired_slugs WHERE slug=?1)",[slug],|r|r.get(0))?)
    }
    pub fn create(&self, n: &str, slug: &str) -> Result<i64> {
        let id = self.0.query_row(
            "INSERT INTO workspaces(name,slug) VALUES(?,?) RETURNING id",
            [n, slug],
            |r| r.get(0),
        )?;
        self.0
            .execute("INSERT INTO memberships VALUES(?,?,'admin')", [id, self.1])?;
        Ok(id)
    }
    pub fn remember(&self) -> Result<()> {
        self.0.execute(
            "UPDATE users SET last_workspace=? WHERE id=?",
            [self.2, self.1],
        )?;
        Ok(())
    }
    pub fn update(&self, n: &str, slug: &str) -> Result<()> {
        self.0.execute(
            "UPDATE workspaces SET name=?,slug=? WHERE id=?",
            params![n, slug, self.2],
        )?;
        Ok(())
    }
    pub fn leave(&self) -> Result<()> {
        self.0.execute(
            "DELETE FROM memberships WHERE workspace_id=? AND user_id=?",
            [self.2, self.1],
        )?;
        Ok(())
    }
    pub fn member(&self, username: &str, role: Option<&str>) -> Result<()> {
        let count = if let Some(role) = role {
            self.0.execute("UPDATE memberships SET role=? WHERE workspace_id=? AND user_id=(SELECT id FROM users WHERE username=?)",params![role,self.2,username])?
        } else {
            self.0.execute("DELETE FROM memberships WHERE workspace_id=? AND user_id=(SELECT id FROM users WHERE username=?)",params![self.2,username])?
        };
        ensure!(count == 1);
        Ok(())
    }
    pub fn invite(&self, username: Option<&str>, role: &str) -> Result<String> {
        if let Some(n) = username {
            ensure!(valid_username(n));
        }
        let token = crate::issuer::secret()?;
        self.0.execute("DELETE FROM invitations WHERE workspace_id=? AND (created<=unixepoch()-604800 OR (recipient IS NULL AND username IN (SELECT username FROM users)))",[self.2])?;
        ensure!(self.0.execute("INSERT INTO invitations(token,workspace_id,sender,username,recipient,role)
      SELECT ?1,?2,?3,?4,(SELECT id FROM users WHERE username=?4),?5
      WHERE NOT EXISTS(SELECT 1 FROM memberships m JOIN users u ON u.id=m.user_id WHERE m.workspace_id=?2 AND u.username=?4)",params![token,self.2,self.1,username,role])?==1);
        Ok(token)
    }
    pub fn revoke(&self, token: &str) -> Result<()> {
        ensure!(
            self.0.execute(
                "DELETE FROM invitations WHERE token=? AND workspace_id=?",
                params![token, self.2]
            )? == 1,
            rusqlite::Error::QueryReturnedNoRows
        );
        Ok(())
    }
    pub fn respond(&self, token: &str, accept: bool) -> Result<Value> {
        let (id,role):(i64,String)=self.0.query_row("SELECT i.workspace_id,i.role FROM invitations i JOIN memberships m ON m.workspace_id=i.workspace_id AND m.user_id=i.sender AND m.role='admin' JOIN workspaces w ON w.id=i.workspace_id AND w.personal_owner IS NULL WHERE i.token=?1 AND i.created>unixepoch()-604800 AND ((i.username IS NULL AND i.recipient IS NULL) OR i.recipient=?2) AND NOT EXISTS(SELECT 1 FROM memberships WHERE user_id=?2 AND workspace_id=i.workspace_id)",params![token,self.1],|r|Ok((r.get(0)?,r.get(1)?)))?;
        self.0
            .execute("DELETE FROM invitations WHERE token=?", [token])?;
        if accept {
            self.0.execute(
                "INSERT INTO memberships VALUES(?,?,?)",
                params![id, self.1, role],
            )?;
            self.0.execute(
                "DELETE FROM invitations WHERE workspace_id=? AND recipient=?",
                [id, self.1],
            )?;
        }
        Ok(json!({"id":id}))
    }
    pub fn details(&self, admin: bool) -> Result<Value> {
        if !admin {
            return Ok(json!({}));
        }
        let members=self.0.prepare("SELECT username,role,user_id=?1,role='admin' AND (SELECT count(*) FROM memberships WHERE workspace_id=?2 AND role='admin')=1 FROM memberships JOIN users ON user_id=id WHERE workspace_id=?2 ORDER BY username")?.query_map([self.1,self.2],|r|Ok(json!({"username":r.get::<_,String>(0)?,"role":r.get::<_,String>(1)?,"self":r.get::<_,bool>(2)?,"protected":r.get::<_,bool>(3)?})))?.collect::<rusqlite::Result<Vec<_>>>()?;
        let pending=self.0.prepare("SELECT token,role,username,created FROM invitations WHERE workspace_id=? AND created>unixepoch()-604800 AND (recipient IS NOT NULL OR username IS NULL OR username NOT IN (SELECT username FROM users)) ORDER BY created DESC,rowid DESC")?.query_map([self.2],|r|{
        let mut item=json!({"id":r.get::<_,String>(0)?,"role":r.get::<_,String>(1)?});
        if let Some(username)=r.get::<_,Option<String>>(2)? {item["username"]=json!(username);} else {item["createdAt"]=json!(r.get::<_,i64>(3)?*1000);}
        Ok(item)
    })?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(json!({"members":members,"pending":pending}))
    }
}

pub fn valid_username(n: &str) -> bool {
    (1..=64).contains(&n.len())
        && n.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
}

impl Store<'_> {
    pub fn list(&self) -> Result<Value> {
        let spaces=self.0.prepare("SELECT w.id,w.name,w.slug,m.role,w.personal_owner IS NOT NULL,w.id=u.last_workspace
            FROM memberships m JOIN workspaces w ON w.id=m.workspace_id JOIN users u ON u.id=m.user_id
            WHERE m.user_id=? ORDER BY w.personal_owner IS NULL,w.id")?
            .query_map([self.1],|r|Ok(json!({"id":r.get::<_,i64>(0)?.to_string(),"name":r.get::<_,String>(1)?,"slug":r.get::<_,String>(2)?,"role":r.get::<_,String>(3)?,"personal":r.get::<_,bool>(4)?,"last":r.get::<_,Option<bool>>(5)?.unwrap_or(false)})))?.collect::<rusqlite::Result<Vec<_>>>()?;
        let invitations=self.0.prepare("SELECT i.token,w.name,u.username,i.role FROM invitations i JOIN workspaces w ON w.id=i.workspace_id JOIN users u ON u.id=i.sender
            WHERE i.recipient=? AND i.created>unixepoch()-604800 ORDER BY i.rowid DESC")?.query_map([self.1],|r|Ok(json!({"id":r.get::<_,String>(0)?,"name":r.get::<_,String>(1)?,"from":r.get::<_,String>(2)?,"role":r.get::<_,String>(3)?})))?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(json!({"spaces":spaces,"invitations":invitations}))
    }
}

pub fn preview(db: &Connection, token: &str) -> Result<Value> {
    Ok(db.query_row("SELECT w.name,u.username,i.role,i.username FROM invitations i
        JOIN workspaces w ON w.id=i.workspace_id JOIN users u ON u.id=i.sender WHERE token=? AND i.created>unixepoch()-604800
        AND (i.recipient IS NOT NULL OR i.username IS NULL OR i.username NOT IN (SELECT username FROM users))",[token],|r|Ok(json!({"name":r.get::<_,String>(0)?,"from":r.get::<_,String>(1)?,"role":r.get::<_,String>(2)?,"username":r.get::<_,Option<String>>(3)?})))?)
}

pub fn eligible(db: &Connection, token: &str, username: &str) -> Result<()> {
    ensure!(db.query_row("SELECT EXISTS(SELECT 1 FROM invitations WHERE token=?1 AND recipient IS NULL AND (username IS NULL OR username=?2) AND created>unixepoch()-604800 AND NOT EXISTS(SELECT 1 FROM users WHERE username=?2))",[token,username],|r|r.get::<_,bool>(0))?);
    Ok(())
}
pub fn enroll(
    db: &Connection,
    token: &str,
    username: &str,
    encoded: &str,
    session: &str,
) -> Result<()> {
    let id:i64=db.query_row("INSERT INTO users(username,password_hash) SELECT ?1,?2 FROM invitations WHERE token=?3 AND recipient IS NULL AND (username IS NULL OR username=?1) AND created>unixepoch()-604800 RETURNING id",params![username,encoded,token],|r|r.get(0))?;
    db.execute(
        "UPDATE invitations SET recipient=? WHERE token=?",
        params![id, token],
    )?;
    db.execute(
        "INSERT INTO browser_sessions(hash,user_id,expires) VALUES(?,?,unixepoch()+86400)",
        params![session, id],
    )?;
    Ok(())
}
