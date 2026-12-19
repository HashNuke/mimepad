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
    enabled: bool,
    checks: Arc<Semaphore>,
    attempts: Arc<Mutex<Vec<Instant>>>,
}

impl Sessions {
    pub fn new(repo: Arc<Repository>, enabled: bool) -> Self {
        Self {
            repo,
            enabled,
            checks: Arc::new(Semaphore::new(2)),
            attempts: Default::default(),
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
    pub async fn login(&self, name: String, password: String) -> anyhow::Result<Option<String>> {
        if !self.enabled || name.len() > 64 || password.is_empty() {
            return Ok(None);
        }
        let permit = self.checks.clone().try_acquire_owned()?;
        {
            let mut times = self
                .attempts
                .lock()
                .map_err(|_| anyhow::anyhow!("login limiter unavailable"))?;
            times.retain(|t| t.elapsed() < Duration::from_secs(60));
            anyhow::ensure!(times.len() < 30, "login rate exceeded");
            times.push(Instant::now());
        }
        let repo = self.repo.clone();
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            let user = repo.credentials(&name)?;
            let Some((id, encoded)) = user.clone().or(repo.credentials("owner")?) else {
                return Ok(None);
            };
            if !password::matches(&encoded, &password) || user.is_none() {
                return Ok(None);
            }
            let token = secret()?;
            Ok(repo
                .issue_session(id, &encoded, &hash(&token))?
                .then_some(token))
        })
        .await?
    }
}
