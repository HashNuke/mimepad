//! Laravel queries for synchronous repositories. Each operation owns its connection,
//! including temporary views used to restrict folder access.
use laravel::{
    config::database::{ConnectionConfig, SqliteOptions, SqliteSynchronous},
    db,
};
use std::{
    cell::RefCell,
    path::Path,
    sync::{
        Arc, LazyLock,
        atomic::{AtomicU64, Ordering},
    },
};

macro_rules! bind {
    ($($value:expr),* $(,)?) => {
        [$($crate::storage::value(&$value)),*]
    };
}
pub(crate) use bind;
pub fn value<'a>(input: impl Into<db::Value<'a>>) -> db::Value<'static> {
    input.into().into_owned()
}

#[derive(Debug)]
pub enum Error {
    Missing,
    Busy,
    Constraint(&'static str),
    Database,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Missing => "Query returned no rows",
            Self::Busy => "database is busy",
            Self::Constraint(message) => message,
            Self::Database => "database operation failed",
        })
    }
}
impl std::error::Error for Error {}
impl From<laravel::Error> for Error {
    fn from(error: laravel::Error) -> Self {
        if let Some(db::DatabaseError::Database(server)) = error.downcast_ref::<db::DatabaseError>()
        {
            use db::ErrorKind::*;
            if matches!(server.kind, Busy | Locked) {
                return Self::Busy;
            }
            // SQLite extended constraint codes (including trigger RAISE) share
            // the low byte 19. Laravel classifies some of these as Other.
            if server
                .code
                .as_deref()
                .and_then(|code| code.parse::<u32>().ok())
                .is_some_and(|code| code & 255 == 19)
                || matches!(
                    server.kind,
                    UniqueViolation | ForeignKeyViolation | CheckViolation | NotNullViolation
                )
            {
                return Self::Constraint(match server.message.as_str() {
                    "UNIQUE constraint failed: folders.workspace_id, folders.parent, folders.label"
                    | "UNIQUE constraint failed: folders.workspace_id, folders.name" => {
                        "duplicate folder"
                    }
                    "last admin" => "last admin",
                    "UNIQUE constraint failed: workspaces.slug" => {
                        "UNIQUE constraint failed: workspaces.slug"
                    }
                    _ => "database constraint failed",
                });
            }
        }
        Self::Database
    }
}
pub type Result<T> = std::result::Result<T, Error>;

// The CLI, Tokio blocking pool and background threads share this driver. The
// runtime keeps timers and SQLite workers available even on a single-threaded caller.
fn run<T>(future: impl Future<Output = laravel::Result<T>>) -> Result<T> {
    static DRIVER: LazyLock<tokio::runtime::Runtime> = LazyLock::new(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .expect("database runtime")
    });
    let _guard = DRIVER.enter();
    Ok(futures_executor::block_on(tokio::task::unconstrained(
        future,
    ))?)
}

// Model queries resolve their connection by name in the current application.
// Register one per operation so temporary folder views never cross requests.
struct Registration {
    app: laravel::Application,
    manager: laravel::container::Inject<db::DatabaseManager>,
    name: String,
}
impl Drop for Registration {
    fn drop(&mut self) {
        self.manager.remove_connection(&self.name);
    }
}

pub struct Session {
    registration: Option<Arc<Registration>>,
    db: db::Connection,
    tx: RefCell<Option<db::Transaction<'static>>>,
}
impl Session {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        Self::connect(path.as_ref(), false, None)
    }
    pub fn inspect(path: &Path) -> Result<Self> {
        Self::connect(path, true, None)
    }
    pub fn registered(path: &Path, app: &laravel::Application) -> Result<Self> {
        Self::connect(path, false, Some(app))
    }
    fn connect(path: &Path, read_only: bool, app: Option<&laravel::Application>) -> Result<Self> {
        if !path.symlink_metadata().is_ok_and(|meta| meta.is_file()) {
            return Err(Error::Database);
        }
        let options = SqliteOptions::new()
            .filename(path)
            .read_only(read_only)
            .synchronous(SqliteSynchronous::Full);
        let mut config = ConnectionConfig::sqlite(options);
        config.max_connections = 1;
        config.idle_timeout = None;
        config.max_lifetime = None;
        let (db, registration) = if let Some(app) = app {
            static NEXT: AtomicU64 = AtomicU64::new(1);
            let name = format!("notebook_{}", NEXT.fetch_add(1, Ordering::Relaxed));
            let manager = run(async { Ok(app.resolve::<db::DatabaseManager>().await) })?;
            manager.add_connection(&name, config);
            let registration = Arc::new(Registration {
                app: app.clone(),
                manager,
                name,
            });
            (
                registration.manager.connection(&registration.name)?,
                Some(registration),
            )
        } else {
            // Bootstrap and independent fixtures predate the application.
            (
                db::DatabaseManager::new(&Default::default(), ".").connect(config)?,
                None,
            )
        };
        #[cfg(test)]
        db.listen(|_| QUERIES.set(QUERIES.get() + 1));
        Ok(Self {
            registration,
            db,
            tx: RefCell::new(None),
        })
    }
    pub fn orm<T>(&self, future: impl Future<Output = laravel::Result<T>>) -> Result<T> {
        let reg = self.registration.as_ref().ok_or(Error::Database)?;
        let mut tx = self.tx.borrow_mut();
        run(reg.app.scope(async || {
            db::using_connection(&reg.name, async {
                match tx.as_mut() {
                    Some(tx) => tx.scope(async |_| future.await).await,
                    None => future.await,
                }
            })
            .await
        }))
    }
    pub fn transaction(&self) -> Result<Self> {
        let tx = run(self.db.begin())?;
        Ok(Self {
            registration: self.registration.clone(),
            db: self.db.clone(),
            tx: RefCell::new(Some(tx)),
        })
    }
    pub fn write(&self) -> Result<Self> {
        let tx = self.transaction()?;
        // Laravel begins deferred. Reserve the SQLite writer before reading any
        // authorization or revision state, without changing rows or firing triggers.
        tx.execute("UPDATE users SET id=id WHERE 0", [])?;
        Ok(tx)
    }
    pub fn commit(self) -> Result<()> {
        let tx = self.tx.borrow_mut().take().expect("transaction");
        run(tx.commit())
    }
    fn with_query<T>(
        &self,
        sql: &'static str,
        params: impl IntoIterator<Item = db::Value<'static>>,
        f: impl FnOnce(db::Query<'_>) -> Result<T>,
    ) -> Result<T> {
        let mut tx = self.tx.borrow_mut();
        let query = match tx.as_mut() {
            Some(tx) => tx.query(sql),
            None => self.db.query(sql),
        };
        f(params.into_iter().fold(query, |q, p| q.bind(p)))
    }
    pub fn each_while<T: db::FromRow + Send + 'static>(
        &self,
        sql: &'static str,
        params: impl IntoIterator<Item = db::Value<'static>>,
        mut visit: impl FnMut(T) -> bool,
    ) -> Result<()> {
        use laravel::stream::TryStreamExt;
        self.with_query(sql, params, |q| {
            run(async {
                let mut rows = q.cursor_as::<T>();
                while let Some(row) = rows.try_next().await? {
                    if !visit(row) {
                        break;
                    }
                }
                Ok(())
            })
        })
    }
    pub fn each<T: db::FromRow>(
        &self,
        sql: &'static str,
        params: impl IntoIterator<Item = db::Value<'static>>,
        mut visit: impl FnMut(T),
    ) -> Result<()> {
        self.with_query(sql, params, |q| {
            run(q.each_as(|row| {
                visit(row);
                std::future::ready(Ok(()))
            }))
        })
    }
    pub fn all<T: db::FromRow>(
        &self,
        sql: &'static str,
        params: impl IntoIterator<Item = db::Value<'static>>,
    ) -> Result<Vec<T>> {
        self.with_query(sql, params, |q| run(q.select_as()))
    }
    #[cfg(test)]
    pub fn rows(
        &self,
        sql: &'static str,
        params: impl IntoIterator<Item = db::Value<'static>>,
    ) -> Result<Vec<db::Row>> {
        self.with_query(sql, params, |q| run(q.select()))
    }
    pub fn optional<T: db::FromRow>(
        &self,
        sql: &'static str,
        params: impl IntoIterator<Item = db::Value<'static>>,
    ) -> Result<Option<T>> {
        self.with_query(sql, params, |q| run(q.select_one_as()))
    }
    pub fn one<T: db::FromRow>(
        &self,
        sql: &'static str,
        params: impl IntoIterator<Item = db::Value<'static>>,
    ) -> Result<T> {
        self.optional(sql, params)?.ok_or(Error::Missing)
    }
    pub fn exists(
        &self,
        sql: &'static str,
        params: impl IntoIterator<Item = db::Value<'static>>,
    ) -> Result<bool> {
        self.with_query(sql, params, |q| Ok(run(q.select_one())?.is_some()))
    }
    pub fn execute(
        &self,
        sql: &'static str,
        params: impl IntoIterator<Item = db::Value<'static>>,
    ) -> Result<usize> {
        self.with_query(sql, params, |q| {
            Ok(run(q.statement())?.rows_affected() as usize)
        })
    }
    pub fn batch(&self, sql: &'static str) -> Result<()> {
        self.with_query(sql, [], |q| run(q.unprepared()).map(|_| ()))
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        if let Some(tx) = self.tx.get_mut().take() {
            let _ = run(tx.rollback());
        }
    }
}

#[cfg(test)]
thread_local! {
    static QUERIES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}
#[cfg(test)]
pub fn count_queries<T>(action: impl FnOnce() -> T) -> (T, usize) {
    QUERIES.set(0);
    let result = action();
    (result, QUERIES.get())
}
