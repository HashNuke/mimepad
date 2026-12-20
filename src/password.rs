use anyhow::{Context, Result, anyhow, ensure};
use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier, password_hash::SaltString};
use std::{fs, io::Write, path::Path};

pub fn hash(password: &str) -> Result<String> {
    let mut random = [0; 16];
    getrandom::fill(&mut random).map_err(|e| anyhow!("generate password salt: {e}"))?;
    let salt = SaltString::encode_b64(&random).map_err(|e| anyhow!("encode salt: {e}"))?;
    Ok(Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map_err(|e| anyhow!("hash password: {e}"))?
        .to_string())
}

pub fn validate(encoded: &str) -> Result<()> {
    let parsed = PasswordHash::new(encoded).map_err(|_| anyhow!("invalid owner_password_hash"))?;
    ensure!(
        parsed.algorithm.as_str() == "argon2id" && parsed.salt.is_some() && parsed.hash.is_some(),
        "expected a salted Argon2id owner_password_hash"
    );
    argon2::Params::try_from(&parsed).map_err(|_| anyhow!("invalid Argon2id parameters"))?;
    Ok(())
}

pub fn matches(encoded: &str, password: &str) -> bool {
    PasswordHash::new(encoded).is_ok_and(|hash| {
        Argon2::default()
            .verify_password(password.as_bytes(), &hash)
            .is_ok()
    })
}

use crate::notes::Repository;
use rusqlite::{TransactionBehavior, params};

fn read_password(name: &str, from_stdin: bool) -> Result<String> {
    use std::io::{IsTerminal, Read};
    let stdin = std::io::stdin();
    let password = if from_stdin {
        ensure!(
            !stdin.is_terminal(),
            "redirect a password file or pipe into --password-stdin"
        );
        let mut bytes = Vec::new();
        stdin.lock().take(4099).read_to_end(&mut bytes)?;
        if bytes.last() == Some(&b'\n') {
            bytes.pop();
            if bytes.last() == Some(&b'\r') {
                bytes.pop();
            }
        }
        let value = String::from_utf8(bytes).map_err(|_| anyhow!("expected a UTF-8 password"))?;
        ensure!(!value.contains(['\n', '\r']), "expected one password line");
        value
    } else {
        ensure!(
            stdin.is_terminal(),
            "a terminal is required for password prompts"
        );
        rpassword::prompt_password(format!("New password for {name}: "))?
    };
    ensure!(
        !password.is_empty() && password.len() <= 4096,
        "enter a password of 1 to 4096 bytes"
    );
    if !from_stdin {
        ensure!(
            password == rpassword::prompt_password("Confirm password: ")?,
            "passwords differ, please retry"
        );
    }
    hash(&password)
}

fn check_name(name: &str) -> Result<()> {
    ensure!(
        crate::spaces::valid_username(name),
        "use 1–64 letters (A–Z, a–z), digits, dots, underscores or hyphens"
    );
    Ok(())
}

fn preflight(db: &rusqlite::Connection, name: &str) -> Result<bool> {
    let (first, configured): (bool, bool) = db.query_row(
        "SELECT username='',password_hash IS NOT NULL FROM users WHERE id=1",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    ensure!(
        !first || (!configured && !Repository::seed_has_data(db)?),
        "notebook changed during setup, retry to recover it"
    );
    ensure!(
        first || configured,
        "recover the existing notebook with mimepad password owner before adding accounts"
    );
    ensure!(
        !db.prepare("SELECT 1 FROM users WHERE username=?")?
            .exists([name])?,
        "username already exists, choose another or run mimepad password {name}"
    );
    Ok(first)
}

pub fn add(repo: &Repository, name: &str, from_stdin: bool) -> Result<()> {
    use std::io::IsTerminal;
    check_name(name)?;
    let first = preflight(&repo.connect()?, name)?;
    ensure!(
        from_stdin || std::io::stdin().is_terminal(),
        "use --password-stdin with a pipe or file for scripted setup"
    );
    let encoded = read_password(name, from_stdin)?;
    let mut db = repo.connect()?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    ensure!(
        preflight(&tx, name)? == first,
        "another setup completed, check the accounts before retrying"
    );
    if first {
        tx.execute(
            "UPDATE users SET username=?,password_hash=? WHERE id=1 AND username='' AND password_hash IS NULL",
            params![name, encoded],
        )?;
    } else {
        insert(&tx, name, &encoded)?;
    }
    tx.commit()?;
    eprintln!("Created account {name} with a Personal workspace.");
    if first {
        eprintln!("Start or restart MimePad and sign in as {name}.");
    }
    Ok(())
}

pub(crate) fn insert(db: &rusqlite::Connection, name: &str, encoded: &str) -> Result<()> {
    db.execute(
        "INSERT INTO users(username,password_hash) VALUES(?,?)",
        params![name, encoded],
    )?;
    Ok(())
}

pub fn reset(repo: &Repository, name: &str) -> Result<()> {
    check_name(name)?;
    ensure!(
        repo.connect()?
            .prepare("SELECT 1 FROM users WHERE username=?")?
            .exists([name])?,
        "unknown account, use mimepad adduser <username> for first setup"
    );
    let encoded = read_password(name, false)?;
    save(repo, name, &encoded)?;
    eprintln!("Password saved for {name}.");
    Ok(())
}

pub fn save(repo: &Repository, name: &str, encoded: &str) -> Result<()> {
    let mut db = repo.connect()?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let id: i64 = tx
        .query_row(
            "UPDATE users SET password_hash=? WHERE username=? RETURNING id",
            params![encoded, name],
            |r| r.get(0),
        )
        .context("unknown user")?;
    tx.execute("DELETE FROM oauth_grants WHERE user_id=?", [id])?;
    tx.commit()?;
    Ok(())
}

pub fn import(path: &Path, repo: &Repository, encoded: &str) -> Result<()> {
    let path = path.canonicalize()?;
    let parent = path.parent().context("missing config directory")?;
    let directory = fs::File::open(parent)?;
    directory.lock()?;
    let source = fs::read_to_string(&path)?;
    let mut doc = source
        .parse::<toml_edit::DocumentMut>()
        .map_err(|_| anyhow!("invalid config"))?;
    let oauth = doc
        .get_mut("oauth")
        .and_then(|v| v.as_table_like_mut())
        .context("missing oauth config")?;
    ensure!(
        oauth.get("owner_password_hash").and_then(|v| v.as_str()) == Some(encoded),
        "configuration changed during import, restart"
    );
    // A crash between these two writes leaves identical hashes. Never restore an old password.
    let changed=repo.connect()?.execute(
        "UPDATE users SET password_hash=?1 WHERE id=1 AND (password_hash IS NULL OR password_hash=?1)",
        [encoded],
    )?;
    ensure!(
        changed == 1,
        "database owner password differs, remove the obsolete owner_password_hash from config"
    );
    oauth.remove("owner_password_hash");
    let mut temp = tempfile::NamedTempFile::new_in(parent)?;
    temp.write_all(doc.to_string().as_bytes())?;
    temp.as_file().sync_all()?;
    ensure!(
        fs::read_to_string(&path)? == source,
        "configuration changed during import"
    );
    temp.persist(&path)
        .context("could not remove migrated owner_password_hash")?;
    directory.sync_all()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn retry_cleanup_cannot_revert_a_changed_password() -> Result<()> {
        let scratch = Path::new(env!("CARGO_MANIFEST_DIR")).join("tmp");
        fs::create_dir_all(&scratch)?;
        let dir = tempfile::tempdir_in(scratch)?;
        let config = dir.path().join("config.toml");
        let repo = Repository::open(dir.path(), &url::Url::parse("https://example.com/mcp")?)
            .await?
            .0;
        let old = hash("test password")?;
        let initial = "# network\n[oauth]\nresource='https://example.com/mcp'\n";
        let stale = format!("{initial}owner_password_hash='{old}'\n");
        fs::write(&config, &stale)?;

        repo.connect()?
            .execute("UPDATE users SET username='owner' WHERE id=1", [])?;
        save(&repo, "owner", &old)?;
        import(&config, &repo, &old)?;
        assert_eq!(fs::read_to_string(&config)?, initial);
        fs::write(&config, &stale)?;
        let new = hash("different password")?;
        save(&repo, "owner", &new)?;
        assert!(import(&config, &repo, &old).is_err());
        assert_eq!(fs::read_to_string(&config)?, stale);
        assert_eq!(
            repo.connect()?
                .query_row("SELECT password_hash FROM users WHERE id=1", [], |r| r
                    .get::<_, String>(
                    0
                ))?,
            new
        );
        Ok(())
    }
}
