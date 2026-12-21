//! TIL: a Today I Learned notebook. Anyone reads it, and one password writes it.
//!
//! Everything it is told comes from the environment:
//!
//! ```text
//! TIL_PASSWORD        the password that writes (required)
//! SESSION_SECRET      the key that signs session cookies; `openssl rand -base64 32`
//! SESSION_EPOCH       raise it to end every session at once (1)
//! TURSO_DATABASE_URL  libsql://NAME.turso.io, or DATABASE_URL in its place
//! TURSO_AUTH_TOKEN    the token for it
//! SQLITE_PATH         the file used when no URL is given (til.db); only in `til_local`, which links SQLite
//! PORT                the port to listen on (8080)
//! TZ                  the zone that times are shown in: Asia/Seoul, UTC or an offset such as +09:00 (Asia/Seoul)
//! INSECURE_COOKIES    any value leaves `Secure` off the cookie, for http://localhost
//! TIL_LOG             log levels, as `info,keratine=warn` (info)
//! ```

mod auth;
mod clock;
mod ratelimit;
mod routes;
mod store;
mod templates;
mod views;

use std::io::Write;
use std::time::Duration;

use kera_log::{error, info, warn, Console, Logger};
use keratine::Shutdown;
use keratine_db::{scheme_of, Database, DbError};
use keratine_libsql::LibsqlOptions;
use keratine_static::StaticFiles;

use auth::{Auth, AuthSettings};
use routes::Context;
use store::Store;

/// The first of `names` that the environment sets to more than blanks, trimmed.
fn env_of(names: &[&str]) -> Option<String> {
    for name in names {
        if let Ok(value) = std::env::var(name) {
            let value = value.trim();
            if !value.is_empty() {
                return Some(value.to_string());
            }
        }
    }
    None
}

#[cfg(feature = "sqlite")]
fn open_file(path: &str) -> Result<Database, DbError> {
    // One writer at a time, so a small pool is the safe one.
    Ok(keratine_sqlite::SqliteOptions::file(path).pool(4))
}

#[cfg(not(feature = "sqlite"))]
fn open_file(_path: &str) -> Result<Database, DbError> {
    Err(DbError::usage("이 바이너리에는 SQLite 가 없습니다. TURSO_DATABASE_URL 을 주거나, 로컬 파일을 쓰려면 //:til_local 을 실행하세요"))
}

/// The pool over the database that the environment names: a libSQL server by its URL, or else a local SQLite file.
fn open_database() -> Result<Database, DbError> {
    let url = match env_of(&["TURSO_DATABASE_URL", "DATABASE_URL"]) {
        Some(url) => url,
        None => return open_file(&env_of(&["SQLITE_PATH"]).unwrap_or_else(|| "til.db".to_string())),
    };
    if let Some(path) = url.strip_prefix("file:") {
        return open_file(path.split('?').next().unwrap_or(path));
    }
    if scheme_of(&url).is_none() {
        return Err(DbError::usage("데이터베이스 URL 에 스킴이 없습니다. libsql://NAME.turso.io 처럼 쓰세요"));
    }
    let mut options = LibsqlOptions::from_url(&url)?;
    if let Some(token) = env_of(&["TURSO_AUTH_TOKEN"]) {
        options = options.auth_token(&token)?;
    }
    // A connection of this driver holds no socket, so the pool only has to be as large as the server's workers.
    Ok(options.pool(32))
}

fn fail(log: &Logger, message: &str) -> ! {
    error!(log, "{}", message);
    std::process::exit(1)
}

fn main() {
    // Before anything starts a thread, since a thread started earlier would not have the signals blocked: from here on
    // SIGTERM and SIGINT wait for `stop_on`, below.
    let shutdown = match Shutdown::subscribe() {
        Ok(shutdown) => shutdown,
        Err(error) => {
            let _ = writeln!(std::io::stderr(), "시그널을 받을 수 없습니다: {}", error);
            std::process::exit(2);
        }
    };

    let levels = env_of(&["TIL_LOG"]).unwrap_or_else(|| "info".to_string());
    let root = match Logger::builder().spec(&levels) {
        Ok(builder) => builder.appender(Console::new()).build(),
        Err(message) => {
            eprintln!("TIL_LOG: {}", message);
            std::process::exit(2);
        }
    };
    let log = root.named("til");

    let session_secret = env_of(&["SESSION_SECRET"]).unwrap_or_default();
    if session_secret.is_empty() {
        // The cookie shows its expiry in clear, so with a key made from the password one leaked cookie lets every
        // candidate password be checked offline, at two hashes each.
        warn!(
            log,
            "경고: SESSION_SECRET 이 비어 있어 비밀번호에서 서명 키를 파생합니다. 쿠키가 유출되면 비밀번호를 오프라인으로 대입할 수 있으니 `openssl rand -base64 32` 로 만든 값을 넣어주세요"
        );
    }
    let auth = match Auth::new(&AuthSettings {
        password: std::env::var("TIL_PASSWORD").unwrap_or_default(),
        session_secret,
        session_epoch: env_of(&["SESSION_EPOCH"]).unwrap_or_default(),
        secure_cookies: std::env::var("INSECURE_COOKIES").unwrap_or_default().is_empty(),
    }) {
        Ok(auth) => auth,
        Err(message) => fail(&log, &message),
    };
    let zone = match clock::zone(&env_of(&["TZ"]).unwrap_or_else(|| "Asia/Seoul".to_string())) {
        Ok(zone) => zone,
        Err(message) => fail(&log, &message),
    };
    let port = match env_of(&["PORT"]).unwrap_or_else(|| "8080".to_string()).parse::<u16>() {
        Ok(port) => port,
        Err(_) => fail(&log, "PORT 는 0 에서 65535 사이의 숫자여야 합니다"),
    };
    let store = match open_database().and_then(Store::open) {
        Ok(store) => store,
        Err(error) => fail(&log, &format!("데이터베이스를 열 수 없습니다: {}", error)),
    };

    let mut app = routes::build(Context { store, auth, zone, files: StaticFiles::new(til_static::files()), log: log.clone() });
    app.logger(root.clone());
    app.log_requests();
    let server = match app.start(port) {
        Ok(server) => server,
        Err(error) => fail(&log, &format!("포트 {} 에서 들을 수 없습니다: {}", port, error)),
    };
    info!(log, "TIL 서버 시작: http://localhost:{}", server.port());

    // Cloud Run sends SIGTERM before it takes an instance away, and SIGKILL 10 s after: the ports close at once, since
    // nothing comes after the signal there, and the requests in flight end within `stop_timeout`'s 5 s.
    let stopped = server.stop_on(shutdown);
    info!(log, "TIL 서버 종료: {} ms", stopped.took.as_millis());
    // The console writes from a thread of its own, so what it holds, "종료" included, is written before the exit.
    if !root.flush(Duration::from_secs(1)) {
        let _ = writeln!(std::io::stderr(), "로그 일부를 쓰지 못했습니다");
    }
}

#[cfg(all(test, feature = "sqlite"))]
mod tests;
