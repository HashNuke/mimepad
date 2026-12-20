// Each integration binary uses a subset of the shared database operations.
#[allow(dead_code)]
#[path = "../src/storage.rs"]
mod storage;
use anyhow::Result;
use std::{fs, path::Path, process::Command};
use storage::Session;

#[test]
fn init_writes_defaults_and_preserves_existing_config() -> Result<()> {
    let scratch = Path::new(env!("CARGO_MANIFEST_DIR")).join("tmp");
    fs::create_dir_all(&scratch)?;
    let dir = tempfile::tempdir_in(scratch)?;
    let home = dir.path();
    let init = |xdg: &Path| {
        Command::new(env!("CARGO_BIN_EXE_mimepad"))
            .env("HOME", home)
            .env("XDG_CONFIG_HOME", xdg)
            .arg("init")
            .output()
    };
    for xdg in [Path::new("relative"), &home.join("xdg")] {
        assert!(init(xdg)?.status.success());
        let path = (if xdg.is_absolute() {
            xdg.to_owned()
        } else {
            home.join(".config")
        })
        .join("mimepad/config.toml");
        let doc = fs::read_to_string(&path)?.parse::<toml::Table>()?;
        assert_eq!(doc["base_url"].as_str(), Some("http://127.0.0.1:8467"));
        assert!(!doc.contains_key("projects_dir"));
        assert_eq!(
            doc["repository_path"].as_str(),
            home.join(".mimepad").to_str()
        );
        assert_eq!(
            doc["oauth"]["resource"].as_str(),
            Some("http://127.0.0.1:8467/mcp")
        );
        fs::write(&path, "# existing settings\n")?;
        assert!(init(xdg)?.status.success());
        assert_eq!(fs::read_to_string(path)?, "# existing settings\n");
    }
    let legacy = home.join("notes");
    fs::create_dir(&legacy)?;
    fs::File::create(legacy.join("mimepad.sqlite3"))?;
    let xdg = home.join("upgrade-config");
    assert!(init(&xdg)?.status.success());
    let doc = fs::read_to_string(xdg.join("mimepad/config.toml"))?.parse::<toml::Table>()?;
    assert_eq!(doc["repository_path"].as_str(), legacy.to_str());
    Ok(())
}

#[test]
fn scripted_account_setup_keeps_password_private() -> Result<()> {
    use std::{io::Write, process::Stdio};
    let dir = tempfile::tempdir_in(Path::new(env!("CARGO_MANIFEST_DIR")).join("tmp"))?;
    let config = dir.path().join("config.toml");
    let data = dir.path().join("data");
    fs::write(
        &config,
        format!("base_url='http://127.0.0.1:8467'\nrepository_path={data:?}\n"),
    )?;
    let run = |name: &str, input: &str| -> Result<_> {
        let mut command = Command::new(env!("CARGO_BIN_EXE_mimepad"));
        let cmd = command
            .arg("--config")
            .arg(&config)
            .args(["adduser", name, "--password-stdin"]);
        let mut child = cmd
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        child.stdin.take().unwrap().write_all(input.as_bytes())?;
        let output = child.wait_with_output()?;
        for bytes in [&output.stdout, &output.stderr] {
            assert!(!String::from_utf8_lossy(bytes).contains("fixture-secret"));
        }
        Ok(output)
    };
    for bad in ["", "\n", "fixture-secret\nsecond\n"] {
        assert!(!run("alex", bad)?.status.success());
    }

    let output = run("alex", " fixture-secret \r\n")?;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!run("alex", "different")?.status.success());
    let db = Session::open(data.join("mimepad.sqlite3"))?;
    db.batch(
        "INSERT INTO workspaces(name,slug) VALUES('Engineering','engineering');
    INSERT INTO memberships VALUES(last_insert_rowid(),1,'admin');",
    )?;
    assert!(run("sam", "fixture-secret")?.status.success());
    assert!(run("owner", "fixture-secret")?.status.success());
    assert_eq!(
        db.one::<i64>("SELECT count(*) FROM memberships WHERE user_id<>1", [])?,
        2
    );
    let users = db.all::<String>("SELECT username FROM users ORDER BY id", [])?;
    assert_eq!(users, ["alex", "sam", "owner"]);
    assert_eq!(
        db.one::<i64>("SELECT count(*) FROM workspaces w JOIN memberships m ON m.workspace_id=w.id AND m.user_id=w.personal_owner",[])?,
        3
    );
    let hash: String = db.one("SELECT password_hash FROM users WHERE username='alex'", [])?;
    use argon2::{Argon2, PasswordHash, PasswordVerifier};
    assert!(
        Argon2::default()
            .verify_password(b" fixture-secret ", &PasswordHash::new(&hash).unwrap())
            .is_ok()
    );
    Ok(())
}

#[test]
fn legacy_notebook_without_a_password_cannot_be_claimed_by_adduser() -> Result<()> {
    let dir = tempfile::tempdir_in(Path::new(env!("CARGO_MANIFEST_DIR")).join("tmp"))?;
    let config = dir.path().join("config.toml");
    fs::write(
        &config,
        format!(
            "base_url='http://127.0.0.1:8467'\nrepository_path={:?}\n",
            dir.path()
        ),
    )?;
    fs::File::create(dir.path().join("mimepad.sqlite3"))?;
    let db = Session::open(dir.path().join("mimepad.sqlite3"))?;
    db.batch(include_str!("../src/schema.sql"))?;
    db.batch("INSERT INTO folders VALUES('work');
        INSERT INTO notes VALUES(42,'work','title','secret',123,456);
        INSERT INTO oauth_grants VALUES(3,'client','resource','redirect','notes','challenge','digest',888,1);")?;
    let secret = dir.path().join("input");
    fs::write(&secret, "fixture")?;
    let result = Command::new(env!("CARGO_BIN_EXE_mimepad"))
        .arg("--config")
        .arg(config)
        .args(["adduser", "alex", "--password-stdin"])
        .stdin(fs::File::open(secret)?)
        .output()?;
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("mimepad password owner"));
    assert_eq!(
        db.one::<String>(
            "SELECT username FROM users JOIN oauth_grants g ON g.user_id=users.id WHERE g.id=3",
            []
        )?,
        "owner"
    );
    Ok(())
}

#[test]
fn interrupted_setup_cannot_claim_a_notebook_populated_by_another_binary() -> Result<()> {
    let dir = tempfile::tempdir_in(Path::new(env!("CARGO_MANIFEST_DIR")).join("tmp"))?;
    let config = dir.path().join("config.toml");
    fs::write(
        &config,
        format!(
            "base_url='http://127.0.0.1:8467'\nrepository_path={:?}\n",
            dir.path()
        ),
    )?;
    let input = dir.path().join("input");
    let run = |value: &str| -> Result<_> {
        fs::write(&input, value)?;
        Ok(Command::new(env!("CARGO_BIN_EXE_mimepad"))
            .arg("--config")
            .arg(&config)
            .args(["adduser", "alex", "--password-stdin"])
            .stdin(fs::File::open(&input)?)
            .output()?)
    };
    assert!(!run("")?.status.success());
    let db = Session::open(dir.path().join("mimepad.sqlite3"))?;
    db.execute(
        "INSERT INTO folders(workspace_id,name) VALUES(1,'private')",
        [],
    )?;
    assert!(!run("fixture")?.status.success());
    assert_eq!(
        db.one::<i64>("SELECT count(*) FROM users WHERE username='alex'", [])?,
        0
    );
    Ok(())
}

#[test]
fn password_reset_requires_a_username() -> Result<()> {
    let result = Command::new(env!("CARGO_BIN_EXE_mimepad"))
        .arg("password")
        .output()?;
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("password <USERNAME>"));
    Ok(())
}

#[test]
fn help_works_for_every_command_without_configuration() -> Result<()> {
    let dir = tempfile::tempdir_in(Path::new(env!("CARGO_MANIFEST_DIR")).join("tmp"))?;
    let help = |args: &[&str]| -> Result<String> {
        let out = Command::new(env!("CARGO_BIN_EXE_mimepad"))
            .env("HOME", dir.path())
            .env("XDG_CONFIG_HOME", dir.path())
            .args(args)
            .output()?;
        assert!(
            out.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let text = String::from_utf8(out.stdout)?;
        assert!(
            text.contains("Usage: mimepad") && text.contains("--config"),
            "{args:?}: {text}"
        );
        Ok(text)
    };
    let root = help(&["--help"])?;
    assert_eq!(root, help(&["help"])?);
    help(&["-h"])?;
    for name in ["init", "password", "adduser", "add-user", "help"] {
        let text = help(&[name, "--help"])?;
        assert_eq!(text, help(&["help", name])?);
        help(&[name, "-h"])?;
        if matches!(name, "password" | "adduser" | "add-user") {
            assert!(text.contains("<USERNAME>"));
        }
        if matches!(name, "adduser" | "add-user") {
            assert!(text.contains("--password-stdin"));
        }
    }
    assert!(dir.path().read_dir()?.next().is_none());
    Ok(())
}

mod session_tests {
    use super::storage::*;
    #[tokio::test]
    async fn laravel_sessions_isolate_temp_views_and_roll_back() -> anyhow::Result<()> {
        std::fs::create_dir_all("tmp")?;
        let root = tempfile::tempdir_in("tmp")?;
        let path = root.path().join("test.sqlite3");
        std::fs::File::create(&path)?;
        let db = Session::open(&path)?;
        db.batch("CREATE TABLE users(id INTEGER PRIMARY KEY, name TEXT UNIQUE)")?;
        {
            let tx = db.write()?;
            tx.batch("CREATE TEMP VIEW allowed AS SELECT * FROM users")?;
            tx.execute("INSERT INTO users(name) VALUES(?)", bind!["x' ?%"])?;
            let name: String = tx.one("SELECT name FROM allowed", [])?;
            assert_eq!(name, "x' ?%");
            assert!(matches!(
                tx.execute("INSERT INTO users(name) VALUES(?)", bind!["x' ?%"]),
                Err(Error::Constraint(_))
            ));
        }
        let tx = db.write()?;
        tx.batch("CREATE TEMP VIEW allowed AS SELECT * FROM users;
        CREATE TRIGGER reject_name BEFORE INSERT ON users WHEN NEW.name='blocked' BEGIN SELECT RAISE(ABORT,'invalid'); END;
        CREATE TRIGGER normalize AFTER INSERT ON users BEGIN UPDATE users SET name=lower(name) WHERE id=NEW.id; END")?;
        assert!(matches!(
            tx.execute("INSERT INTO users(name) VALUES('blocked')", []),
            Err(Error::Constraint(_))
        ));
        let id: i64 = tx.one(
            "INSERT INTO users(name) VALUES(?) RETURNING id",
            bind!["COMMITTED"],
        )?;
        assert_eq!(id, 1);
        tx.commit()?;
        assert_eq!(
            db.one::<String>("SELECT name FROM allowed", [])?,
            "committed"
        );
        let other = Session::open(&path)?;
        assert_eq!(
            other.all::<String>("SELECT name FROM users", [])?,
            ["committed"]
        );
        assert!(other.rows("SELECT * FROM allowed", []).is_err());
        // More than one Tokio cooperative budget on a current-thread runtime.
        for i in 0..300 {
            assert_eq!(other.one::<i32>("SELECT ?", bind![i])?, i);
        }
        Ok(())
    }
}
