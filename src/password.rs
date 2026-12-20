use crate::accounts;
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

fn preflight(db: &crate::storage::Session, name: &str) -> Result<bool> {
    let (first, configured) = accounts::owner_state(db)?;
    ensure!(
        !first || (!configured && !Repository::seed_has_data(db)?),
        "notebook changed during setup, retry to recover it"
    );
    ensure!(
        first || configured,
        "recover the existing notebook with mimepad password owner before adding accounts"
    );
    ensure!(
        !accounts::exists(db, name)?,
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
    let db = repo.connect()?;
    let tx = db.write()?;
    ensure!(
        preflight(&tx, name)? == first,
        "another setup completed, check the accounts before retrying"
    );
    if first {
        accounts::claim(&tx, name, &encoded)?;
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

pub(crate) fn insert(db: &crate::storage::Session, name: &str, encoded: &str) -> Result<()> {
    accounts::insert(db, name, encoded)?;
    Ok(())
}

pub fn reset(repo: &Repository, name: &str) -> Result<()> {
    check_name(name)?;
    ensure!(
        accounts::exists(&repo.connect()?, name)?,
        "unknown account, use mimepad adduser <username> for first setup"
    );
    let encoded = read_password(name, false)?;
    save(repo, name, &encoded)?;
    eprintln!("Password saved for {name}.");
    Ok(())
}

pub fn save(repo: &Repository, name: &str, encoded: &str) -> Result<()> {
    let db = repo.connect()?;
    let tx = db.write()?;
    accounts::change_password(&tx, name, encoded).map_err(|error| match error {
        crate::storage::Error::Missing => anyhow!("unknown user"),
        other => other.into(),
    })?;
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
    ensure!(
        accounts::import_password(&repo.connect()?, encoded)?,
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
        repo.connect()?.execute(
            "INSERT INTO browser_sessions(hash,user_id,expires) VALUES('fixture',1,unixepoch()+60)",
            [],
        )?;
        import(&config, &repo, &old)?;
        assert!(
            !repo
                .connect()?
                .exists("SELECT 1 FROM browser_sessions", [])?
        );
        assert_eq!(fs::read_to_string(&config)?, initial);
        fs::write(&config, &stale)?;
        let new = hash("different password")?;
        save(&repo, "owner", &new)?;
        assert!(import(&config, &repo, &old).is_err());
        assert_eq!(fs::read_to_string(&config)?, stale);
        assert_eq!(
            repo.connect()?
                .one::<String>("SELECT password_hash FROM users WHERE id=1", [])?,
            new
        );
        Ok(())
    }
}

#[tokio::test]
async fn failed_revocation_rolls_back_password_and_reports_storage_error() -> Result<()> {
    std::fs::create_dir_all("tmp")?;
    let dir = tempfile::tempdir_in("tmp")?;
    let repo = Repository::open(dir.path(), &url::Url::parse("https://example.com/mcp")?)
        .await?
        .0;
    let db = repo.connect()?;
    db.batch("UPDATE users SET username='owner',password_hash='old' WHERE id=1;
        INSERT INTO oauth_grants(user_id,client,resource,redirect,challenge,code_hash,code_exp)
        VALUES(1,'client','resource','redirect','s256','old',0);
        CREATE TRIGGER reject_delete BEFORE DELETE ON oauth_grants BEGIN SELECT RAISE(ABORT,'reject'); END;")?;
    assert_eq!(
        save(&repo, "missing", "test").unwrap_err().to_string(),
        "unknown user"
    );
    let err = save(&repo, "owner", "new").unwrap_err();
    assert_eq!(err.to_string(), "database constraint failed");
    assert_eq!(accounts::credential(&db, 1)?.as_deref(), Some("old"));
    Ok(())
}
