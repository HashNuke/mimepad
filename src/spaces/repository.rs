use laravel::{
    db::{self, Values, col, table},
    model::{BelongsTo, HasMany, model},
};
#[model(table = "workspaces")]
pub(crate) struct Workspace {
    pub id: i64,
    pub name: String,
    pub slug: String,
    pub personal_owner: Option<i64>,
    #[has_many]
    pub invitations: HasMany<Invitation>,
}

#[model(table = "invitations")]
pub(crate) struct Invitation {
    #[key]
    #[serde(skip)]
    pub token: String,
    pub workspace_id: i64,
    pub username: Option<String>,
    pub recipient: Option<i64>,
    pub sender: i64,
    pub role: String,
    pub created: i64,
    #[belongs_to]
    pub workspace: BelongsTo<Workspace>,
}

impl Invitation {
    fn current() -> db::Builder<Self> {
        Self::query().filter(db::raw!("created > unixepoch() - 604800"))
    }
}
use crate::storage::Session;
use crate::storage::bind;
use anyhow::{Result, ensure};

use serde_json::{Value, json};
pub(super) struct Store<'a>(pub &'a Session, pub i64, pub i64);

pub fn limit(db: &mut Session, user: i64) -> Result<()> {
    let tx = db.write()?;
    tx.orm(async {
        table("slug_attempts")
            .filter(db::raw!("attempted <= unixepoch()-60"))
            .delete()
            .await
    })?;
    ensure!(tx.execute("INSERT INTO slug_attempts(user_id) SELECT ?1 WHERE (SELECT count(*) FROM slug_attempts WHERE user_id=?1)<30",bind![user])?==1,"unavailable");
    tx.commit()?;
    Ok(())
}

impl Store<'_> {
    pub fn access(&self) -> Result<(String, bool, String)> {
        let (role, owner, slug): (String, Option<i64>, String) = self
            .0
            .orm(async {
                table("memberships")
                    .join("workspaces", col("workspace_id").eq(col("id")))
                    .filter(col("user_id").eq(self.1) & col("workspace_id").eq(self.2))
                    .select(["role", "personal_owner", "slug"])
                    .first()
                    .await
            })?
            .ok_or(crate::storage::Error::Missing)?;
        Ok((role, owner.is_some(), slug))
    }
    pub fn available(&self, slug: &str) -> Result<bool> {
        Ok(!self.0.orm(async {
            db::union_all([
                table("workspaces")
                    .select(["slug"])
                    .filter(col("slug").eq(slug)),
                table("retired_slugs")
                    .select(["slug"])
                    .filter(col("slug").eq(slug)),
            ])
            .exists()
            .await
        })?)
    }
    pub fn create(&self, n: &str, slug: &str) -> Result<i64> {
        let row = self
            .0
            .orm(async { Workspace::create().name(n).slug(slug).await })?;
        self.add_member(row.id, "admin")?;
        Ok(row.id)
    }
    fn add_member(&self, id: i64, role: &str) -> Result<()> {
        self.0.orm(async {
            table("memberships")
                .insert(
                    Values::new()
                        .set("workspace_id", id)
                        .set("user_id", self.1)
                        .set("role", role),
                )
                .await
        })?;
        Ok(())
    }
    pub fn remember(&self) -> Result<()> {
        self.0.orm(async {
            table("users")
                .filter(col("id").eq(self.1))
                .update(Values::new().set("last_workspace", self.2))
                .await
        })?;
        Ok(())
    }
    pub fn update(&self, n: &str, slug: &str) -> Result<()> {
        self.0.orm(async {
            Workspace::query()
                .filter(Workspace::id.eq(self.2))
                .update()
                .name(n)
                .slug(slug)
                .await
        })?;
        Ok(())
    }
    pub fn leave(&self) -> Result<()> {
        self.0.orm(async {
            table("memberships")
                .filter(col("workspace_id").eq(self.2) & col("user_id").eq(self.1))
                .delete()
                .await
        })?;
        Ok(())
    }
    pub fn member(&self, username: &str, role: Option<&str>) -> Result<()> {
        let changed = self.0.orm(async {
            let member = table("memberships").filter(
                col("workspace_id").eq(self.2)
                    & col("user_id").is_in(
                        table("users")
                            .select(["id"])
                            .filter(col("username").eq(username)),
                    ),
            );
            if let Some(role) = role {
                member.update(Values::new().set("role", role)).await
            } else {
                member.delete().await
            }
        })?;
        ensure!(changed > 0);
        Ok(())
    }
    pub fn invite(&self, username: Option<&str>, role: &str) -> Result<String> {
        if let Some(n) = username {
            ensure!(valid_username(n));
        }
        let token = crate::issuer::secret()?;
        self.0.orm(async {
            Invitation::query()
                .filter(Invitation::workspace_id.eq(self.2))
                .filter(
                    db::raw!("created<=unixepoch()-604800")
                        | (Invitation::recipient.is_null()
                            & Invitation::username.is_in(table("users").select(["username"]))),
                )
                .delete()
                .await
        })?;
        ensure!(self.0.execute("INSERT INTO invitations(token,workspace_id,sender,username,recipient,role)
      SELECT ?1,?2,?3,?4,(SELECT id FROM users WHERE username=?4),?5
      WHERE NOT EXISTS(SELECT 1 FROM memberships m JOIN users u ON u.id=m.user_id WHERE m.workspace_id=?2 AND u.username=?4)",bind![token,self.2,self.1,username,role])?==1);
        Ok(token)
    }
    pub fn revoke(&self, token: &str) -> Result<()> {
        let changed = self.0.orm(async {
            Invitation::query()
                .filter(Invitation::token.eq(token) & Invitation::workspace_id.eq(self.2))
                .delete()
                .await
        })?;
        ensure!(changed == 1, crate::storage::Error::Missing);
        Ok(())
    }
    pub fn respond(&self, token: &str, accept: bool) -> Result<Value> {
        let invite = self
            .0
            .orm(async {
                Invitation::current()
                    .filter(
                        Invitation::token.eq(token)
                            & ((Invitation::username.is_null() & Invitation::recipient.is_null())
                                | Invitation::recipient.eq(self.1)),
                    )
                    .has_where(Invitation::workspace, Workspace::personal_owner.is_null())
                    .filter(db::exists(table("memberships").filter(
                        col("workspace_id").eq(col("invitations.workspace_id"))
                            & col("user_id").eq(col("invitations.sender"))
                            & col("role").eq("admin"),
                    )))
                    .filter(!db::exists(table("memberships").filter(
                        col("user_id").eq(self.1)
                            & col("workspace_id").eq(col("invitations.workspace_id")),
                    )))
                    .first()
                    .await
            })?
            .ok_or(crate::storage::Error::Missing)?;
        let id = invite.workspace_id;
        self.0.orm(async {
            Invitation::query()
                .filter(Invitation::token.eq(token) & Invitation::workspace_id.eq(id))
                .delete()
                .await
        })?;
        if accept {
            self.add_member(id, &invite.role)?;
            self.0.orm(async {
                Invitation::query()
                    .filter(Invitation::workspace_id.eq(id) & Invitation::recipient.eq(self.1))
                    .delete()
                    .await
            })?;
        }
        Ok(json!({"id":id}))
    }
    pub fn details(&self, admin: bool) -> Result<Value> {
        if !admin {
            return Ok(json!({}));
        }
        let rows = self.0.orm(async {
            table("memberships")
                .join("users", col("user_id").eq(col("id")))
                .filter(col("workspace_id").eq(self.2))
                .select(["username", "role", "user_id"])
                .order_by("username")
                .get::<(String, String, i64)>()
                .await
        })?;
        let sole_admin = rows.iter().filter(|(_, r, _)| r == "admin").count() == 1;
        let members=rows.into_iter().map(|(username,role,user)|json!({
            "username":username,"role":role,"self":user==self.1,"protected":role=="admin"&&sole_admin
        })).collect::<Vec<_>>();
        let pending = self
            .0
            .orm(async {
                Invitation::current()
                    .filter(Invitation::workspace_id.eq(self.2))
                    .filter(
                        Invitation::recipient.is_not_null()
                            | Invitation::username.is_null()
                            | Invitation::username.is_not_in(table("users").select(["username"])),
                    )
                    .latest(Invitation::created)
                    .order_by(col("rowid").desc())
                    .get()
                    .await
            })?
            .into_iter()
            .map(|invite| {
                let mut item = json!({"id":invite.token,"role":invite.role});
                if let Some(username) = invite.username {
                    item["username"] = json!(username);
                } else {
                    item["createdAt"] = json!(invite.created * 1000);
                }
                item
            })
            .collect::<Vec<_>>();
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
        let rows = self.0.orm(async {
            table("memberships")
                .join("workspaces", col("workspaces.id").eq(col("workspace_id")))
                .join("users", col("users.id").eq(col("user_id")))
                .filter(col("user_id").eq(self.1))
                .select([
                    "workspaces.id",
                    "name",
                    "slug",
                    "role",
                    "personal_owner",
                    "last_workspace",
                ])
                .order_by(db::raw!("personal_owner IS NULL").asc())
                .order_by("workspaces.id")
                .get::<(i64, String, String, String, Option<i64>, Option<i64>)>()
                .await
        })?;
        let spaces=rows.into_iter().map(|(id,name,slug,role,owner,last)|json!({
            "id":id.to_string(),"name":name,"slug":slug,"role":role,"personal":owner.is_some(),"last":Some(id)==last
        })).collect::<Vec<_>>();
        let invitations = self
            .0
            .orm(async {
                invitation_details()
                    .filter(col("recipient").eq(self.1))
                    .select(["token", "name", "users.username", "role"])
                    .latest("invitations.rowid")
                    .get::<(String, String, String, String)>()
                    .await
            })?
            .into_iter()
            .map(|(id, name, from, role)| json!({"id":id,"name":name,"from":from,"role":role}))
            .collect::<Vec<_>>();
        Ok(json!({"spaces":spaces,"invitations":invitations}))
    }
}

fn invitation_details() -> db::Builder {
    table("invitations")
        .join("workspaces", col("workspaces.id").eq(col("workspace_id")))
        .join("users", col("users.id").eq(col("sender")))
        .filter(db::raw!("invitations.created > unixepoch()-604800"))
}

pub fn preview(db: &Session, token: &str) -> Result<Value> {
    let (name, from, role, username): (String, String, String, Option<String>) = db
        .orm(async {
            invitation_details()
                .filter(col("token").eq(token))
                .filter(
                    col("recipient").is_not_null()
                        | col("invitations.username").is_null()
                        | col("invitations.username")
                            .is_not_in(table("users").select(["username"])),
                )
                .select(["name", "users.username", "role", "invitations.username"])
                .first()
                .await
        })?
        .ok_or(crate::storage::Error::Missing)?;
    Ok(json!({"name":name,"from":from,"role":role,"username":username}))
}

pub fn eligible(db: &Session, token: &str, username: &str) -> Result<()> {
    ensure!(db.orm(async {
        Invitation::current()
            .filter(
                Invitation::token.eq(token)
                    & Invitation::recipient.is_null()
                    & (Invitation::username.is_null() | Invitation::username.eq(username)),
            )
            .filter(!db::exists(
                table("users").filter(col("username").eq(username)),
            ))
            .exists()
            .await
    })?);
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
    db.orm(async {
        Invitation::query()
            .filter(Invitation::token.eq(token))
            .update()
            .recipient(id)
            .await
    })?;
    db.orm(async {
        table("browser_sessions")
            .insert(
                Values::new()
                    .set("hash", session)
                    .set("user_id", id)
                    .set("expires", db::raw!("unixepoch()+86400")),
            )
            .await
    })?;
    Ok(())
}
