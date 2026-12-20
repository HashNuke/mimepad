use crate::storage::Session;
use crate::storage::bind;
use anyhow::{Result, ensure};

use serde_json::{Value, json};
pub(super) struct Store<'a>(pub &'a Session, pub i64, pub i64);

pub fn limit(db: &mut Session, user: i64) -> Result<()> {
    let tx = db.write()?;
    tx.execute(
        "DELETE FROM slug_attempts WHERE attempted<=unixepoch()-60",
        [],
    )?;
    ensure!(tx.execute("INSERT INTO slug_attempts(user_id) SELECT ?1 WHERE (SELECT count(*) FROM slug_attempts WHERE user_id=?1)<30",bind![user])?==1,"unavailable");
    tx.commit()?;
    Ok(())
}

impl Store<'_> {
    pub fn access(&self) -> Result<(String, bool, String)> {
        Ok(self.0.one("SELECT role,personal_owner IS NOT NULL,slug FROM memberships JOIN workspaces ON workspace_id=id WHERE user_id=? AND workspace_id=?",bind![self.1,self.2])?)
    }
    pub fn available(&self, slug: &str) -> Result<bool> {
        Ok(self.0.one("SELECT NOT EXISTS(SELECT 1 FROM workspaces WHERE slug=?1 UNION ALL SELECT 1 FROM retired_slugs WHERE slug=?1)",bind![slug])?)
    }
    pub fn create(&self, n: &str, slug: &str) -> Result<i64> {
        let id: i64 = self.0.one(
            "INSERT INTO workspaces(name,slug) VALUES(?,?) RETURNING id",
            bind![n, slug],
        )?;
        self.0.execute(
            "INSERT INTO memberships VALUES(?,?,'admin')",
            bind![id, self.1],
        )?;
        Ok(id)
    }
    pub fn remember(&self) -> Result<()> {
        self.0.execute(
            "UPDATE users SET last_workspace=? WHERE id=?",
            bind![self.2, self.1],
        )?;
        Ok(())
    }
    pub fn update(&self, n: &str, slug: &str) -> Result<()> {
        self.0.execute(
            "UPDATE workspaces SET name=?,slug=? WHERE id=?",
            bind![n, slug, self.2],
        )?;
        Ok(())
    }
    pub fn leave(&self) -> Result<()> {
        self.0.execute(
            "DELETE FROM memberships WHERE workspace_id=? AND user_id=?",
            bind![self.2, self.1],
        )?;
        Ok(())
    }
    pub fn member(&self, username: &str, role: Option<&str>) -> Result<()> {
        let changed = if let Some(role) = role {
            self.0.exists("UPDATE memberships SET role=? WHERE workspace_id=? AND user_id=(SELECT id FROM users WHERE username=?) RETURNING 1",bind![role,self.2,username])?
        } else {
            self.0.exists("DELETE FROM memberships WHERE workspace_id=? AND user_id=(SELECT id FROM users WHERE username=?) RETURNING 1",bind![self.2,username])?
        };
        ensure!(changed);
        Ok(())
    }
    pub fn invite(&self, username: Option<&str>, role: &str) -> Result<String> {
        if let Some(n) = username {
            ensure!(valid_username(n));
        }
        let token = crate::issuer::secret()?;
        self.0.execute("DELETE FROM invitations WHERE workspace_id=? AND (created<=unixepoch()-604800 OR (recipient IS NULL AND username IN (SELECT username FROM users)))",bind![self.2])?;
        ensure!(self.0.execute("INSERT INTO invitations(token,workspace_id,sender,username,recipient,role)
      SELECT ?1,?2,?3,?4,(SELECT id FROM users WHERE username=?4),?5
      WHERE NOT EXISTS(SELECT 1 FROM memberships m JOIN users u ON u.id=m.user_id WHERE m.workspace_id=?2 AND u.username=?4)",bind![token,self.2,self.1,username,role])?==1);
        Ok(token)
    }
    pub fn revoke(&self, token: &str) -> Result<()> {
        ensure!(
            self.0.execute(
                "DELETE FROM invitations WHERE token=? AND workspace_id=?",
                bind![token, self.2]
            )? == 1,
            crate::storage::Error::Missing
        );
        Ok(())
    }
    pub fn respond(&self, token: &str, accept: bool) -> Result<Value> {
        let (id,role):(i64,String)=self.0.one("SELECT i.workspace_id,i.role FROM invitations i JOIN memberships m ON m.workspace_id=i.workspace_id AND m.user_id=i.sender AND m.role='admin' JOIN workspaces w ON w.id=i.workspace_id AND w.personal_owner IS NULL WHERE i.token=?1 AND i.created>unixepoch()-604800 AND ((i.username IS NULL AND i.recipient IS NULL) OR i.recipient=?2) AND NOT EXISTS(SELECT 1 FROM memberships WHERE user_id=?2 AND workspace_id=i.workspace_id)",bind![token,self.1])?;
        self.0
            .execute("DELETE FROM invitations WHERE token=?", bind![token])?;
        if accept {
            self.0.execute(
                "INSERT INTO memberships VALUES(?,?,?)",
                bind![id, self.1, role],
            )?;
            self.0.execute(
                "DELETE FROM invitations WHERE workspace_id=? AND recipient=?",
                bind![id, self.1],
            )?;
        }
        Ok(json!({"id":id}))
    }
    pub fn details(&self, admin: bool) -> Result<Value> {
        if !admin {
            return Ok(json!({}));
        }
        let members=self.0.rows("SELECT username,role,user_id=?1,role='admin' AND (SELECT count(*) FROM memberships WHERE workspace_id=?2 AND role='admin')=1 FROM memberships JOIN users ON user_id=id WHERE workspace_id=?2 ORDER BY username",bind![self.1,self.2])?.iter().map(|r|Ok(json!({"username":r.try_get::<String>(0)?,"role":r.try_get::<String>(1)?,"self":r.try_get::<bool>(2)?,"protected":r.try_get::<bool>(3)?}))).collect::<crate::storage::Result<Vec<_>>>()?;
        let pending=self.0.rows("SELECT token,role,username,created FROM invitations WHERE workspace_id=? AND created>unixepoch()-604800 AND (recipient IS NOT NULL OR username IS NULL OR username NOT IN (SELECT username FROM users)) ORDER BY created DESC,rowid DESC",bind![self.2])?.iter().map(|r|{
        let mut item=json!({"id":r.try_get::<String>(0)?,"role":r.try_get::<String>(1)?});
        if let Some(username)=r.try_get::<Option<String>>(2)? {item["username"]=json!(username);} else {item["createdAt"]=json!(r.try_get::<i64>(3)?*1000);}
        Ok(item)
    }).collect::<crate::storage::Result<Vec<_>>>()?;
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
        let spaces=self.0.rows("SELECT w.id,w.name,w.slug,m.role,w.personal_owner IS NOT NULL,w.id=u.last_workspace
            FROM memberships m JOIN workspaces w ON w.id=m.workspace_id JOIN users u ON u.id=m.user_id
            WHERE m.user_id=? ORDER BY w.personal_owner IS NULL,w.id",bind![self.1])?.iter().map(|r|Ok(json!({"id":r.try_get::<i64>(0)?.to_string(),"name":r.try_get::<String>(1)?,"slug":r.try_get::<String>(2)?,"role":r.try_get::<String>(3)?,"personal":r.try_get::<bool>(4)?,"last":r.try_get::<Option<bool>>(5)?.unwrap_or(false)}))).collect::<crate::storage::Result<Vec<_>>>()?;
        let invitations=self.0.rows("SELECT i.token,w.name,u.username,i.role FROM invitations i JOIN workspaces w ON w.id=i.workspace_id JOIN users u ON u.id=i.sender
            WHERE i.recipient=? AND i.created>unixepoch()-604800 ORDER BY i.rowid DESC",bind![self.1])?.iter().map(|r|Ok(json!({"id":r.try_get::<String>(0)?,"name":r.try_get::<String>(1)?,"from":r.try_get::<String>(2)?,"role":r.try_get::<String>(3)?}))).collect::<crate::storage::Result<Vec<_>>>()?;
        Ok(json!({"spaces":spaces,"invitations":invitations}))
    }
}

pub fn preview(db: &Session, token: &str) -> Result<Value> {
    let (name,from,role,username):(String,String,String,Option<String>)=db.one("SELECT w.name,u.username,i.role,i.username FROM invitations i
        JOIN workspaces w ON w.id=i.workspace_id JOIN users u ON u.id=i.sender WHERE token=? AND i.created>unixepoch()-604800
        AND (i.recipient IS NOT NULL OR i.username IS NULL OR i.username NOT IN (SELECT username FROM users))",bind![token])?;
    Ok(json!({"name":name,"from":from,"role":role,"username":username}))
}

pub fn eligible(db: &Session, token: &str, username: &str) -> Result<()> {
    ensure!(db.one::<bool>("SELECT EXISTS(SELECT 1 FROM invitations WHERE token=?1 AND recipient IS NULL AND (username IS NULL OR username=?2) AND created>unixepoch()-604800 AND NOT EXISTS(SELECT 1 FROM users WHERE username=?2))",bind![token,username])?);
    Ok(())
}
pub fn enroll(
    db: &Session,
    token: &str,
    username: &str,
    encoded: &str,
    session: &str,
) -> Result<()> {
    let id:i64=db.one("INSERT INTO users(username,password_hash) SELECT ?1,?2 FROM invitations WHERE token=?3 AND recipient IS NULL AND (username IS NULL OR username=?1) AND created>unixepoch()-604800 RETURNING id",bind![username,encoded,token])?;
    db.execute(
        "UPDATE invitations SET recipient=? WHERE token=?",
        bind![id, token],
    )?;
    db.execute(
        "INSERT INTO browser_sessions(hash,user_id,expires) VALUES(?,?,unixepoch()+86400)",
        bind![session, id],
    )?;
    Ok(())
}
