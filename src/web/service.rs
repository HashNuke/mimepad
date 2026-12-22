use crate::{
    issuer::{hash, secret},
    notes::Repository,
    password,
};
use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tokio::sync::Semaphore;

#[derive(Clone)]
pub(super) struct Sessions {
    pub repo: Arc<Repository>,
    pub(super) enabled: bool,
    checks: Arc<Semaphore>,
    attempts: Arc<Mutex<Vec<Instant>>>,
    registrations: Arc<Mutex<Vec<Instant>>>,
}

impl Sessions {
    pub fn new(repo: Arc<Repository>, enabled: bool) -> Self {
        Self {
            repo,
            enabled,
            checks: Arc::new(Semaphore::new(2)),
            attempts: Default::default(),
            registrations: Default::default(),
        }
    }
    pub fn current(&self, digest: &str) -> anyhow::Result<Option<(i64, String, Option<String>)>> {
        if !self.enabled {
            return Ok(None);
        }
        self.repo.session(digest)
    }
    pub fn logout(&self, digest: &str) -> anyhow::Result<()> {
        self.repo.revoke_session(digest)
    }
    fn permit(
        &self,
        attempts: &Mutex<Vec<Instant>>,
    ) -> anyhow::Result<tokio::sync::OwnedSemaphorePermit> {
        let permit = self.checks.clone().try_acquire_owned()?;
        {
            let mut times = attempts
                .lock()
                .map_err(|_| anyhow::anyhow!("login limiter unavailable"))?;
            times.retain(|t| t.elapsed() < Duration::from_secs(60));
            anyhow::ensure!(times.len() < 30, "login rate exceeded");
            times.push(Instant::now());
        }
        Ok(permit)
    }
    pub async fn register(
        &self,
        token: String,
        name: String,
        password: String,
    ) -> anyhow::Result<String> {
        anyhow::ensure!(self.enabled && !password.is_empty());
        let permit = self.permit(&self.registrations)?;
        let repo = self.repo.clone();
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            crate::spaces::eligible(&repo, &token, &name)?;
            crate::spaces::register(&repo, &token, &name, &password::hash(&password)?)
        })
        .await?
    }
    pub async fn login(&self, name: String, password: String) -> anyhow::Result<Option<String>> {
        if !self.enabled || name.len() > 64 || password.is_empty() {
            return Ok(None);
        }
        let permit = self.permit(&self.attempts)?;
        let crate::accounts::Authentication::Verified(id, encoded) =
            crate::accounts::authenticate(&self.repo, &name, password, permit).await?
        else {
            return Ok(None);
        };
        let repo = self.repo.clone();
        tokio::task::spawn_blocking(move || {
            let token = secret()?;
            let tx = repo.connect()?.transaction()?;
            crate::accounts::expire_sessions(&tx)?;
            let issued = crate::notes::Repository::issue_session(&tx, id, &encoded, &hash(&token))?;
            tx.commit()?;
            Ok(issued.then_some(token))
        })
        .await?
    }
}

impl Sessions {
    pub fn page(&self, actor: i64, path: &str) -> anyhow::Result<Option<String>> {
        let parts = path.trim_start_matches('/').split('/').collect::<Vec<_>>();
        let (slug, category, id) = match parts.as_slice() {
            ["w", slug] | ["w", slug, "settings"] | ["w", slug, "settings", "members"] => {
                (Some(*slug), "", 0)
            }
            ["w", slug, kind @ ("notes" | "drawings"), id] => (Some(*slug), *kind, id.parse()?),
            [kind @ ("notes" | "drawings"), id] => (None, *kind, id.parse()?),
            _ => anyhow::bail!("missing page"),
        };
        let workspace = self.repo.page_workspace(slug, category, id)?;
        let notebook = self.repo.workspace(actor, workspace);
        if category.is_empty() {
            notebook.authorize(
                &notebook.connect()?,
                crate::library::policy::Permission::Read,
            )?;
            return Ok(None);
        }
        if slug.is_some()
            && crate::secrets::linked(&notebook, category.trim_end_matches('s'), id).is_ok()
        {
            return Ok(None);
        }
        let doc = crate::library::Library(notebook).read(category, id)?;
        Ok(if slug.is_none() {
            doc["url"].as_str().map(str::to_owned)
        } else {
            None
        })
    }
}

impl Sessions {
    pub async fn verify_account(
        &self,
        actor: i64,
        name: &str,
        password: String,
    ) -> anyhow::Result<bool> {
        if !self.enabled || password.is_empty() || password.len() > 4096 {
            return Ok(false);
        }
        let permit = self.permit(&self.attempts)?;
        Ok(
            matches!(crate::accounts::authenticate(&self.repo,name,password,permit).await?,crate::accounts::Authentication::Verified(id,_) if id==actor),
        )
    }
}
