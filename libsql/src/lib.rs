//! A `keratine_db` driver for libSQL servers, such as Turso's and `sqld`, over HTTP.
//!
//! It speaks Hrana over HTTP (`POST /v2/pipeline`, in JSON) through `keratine_client`, so the whole driver is Rattle
//! and a program that links it has no foreign code. libSQL is SQLite's dialect, so the SQL is what
//! `keratine_sqlite` takes, and `Connect::target` names the system `sqlite`.
//!
//! - **One request a statement.** Outside a transaction each call is one HTTP exchange that opens a stream, runs the
//!   statement and closes the stream, so a connection of this driver holds no socket of its own: `keratine_client`
//!   keeps the TLS connections and hands them to whoever sends next.
//! - **A transaction is a stream kept open.** `begin` leaves the stream open, and the baton that the server returns
//!   goes with each later request until `commit` or `rollback` closes it. The server drops a stream that rests for
//!   about ten seconds, and a statement on a dropped stream fails with a `Connection` error.
//! - **Only a SELECT is sent twice.** If a kept connection fails before anything of the response came, a statement
//!   that starts with SELECT is sent once more; any other statement fails, since the server may have run it.
//! - **Values** are SQLite's five: NULL, integer, float, text and blob. An integer travels as text, so all 64 bits
//!   arrive.
//!
//! Left out: read-only transactions, which the server does not enforce and `begin` therefore refuses, `query_each`
//! as a stream (a result is read whole, as the protocol sends it), and WebSocket.

mod base64;
mod wire;

use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use kera_json::Json;
use keratine_client::{Client, ClientConfig, ClientError, Request};
use keratine_db::{Connect, Connection, Database, DbError, DbTarget, DbUrl, Driver, PoolConfig, Row, TransactionOptions, Value};

/// Where a libSQL server is, and the token it asks for.
#[derive(Clone)]
pub struct LibsqlOptions {
    /// `https://host` or `http://host:port`, with no path.
    base: String,
    host: String,
    port: Option<u16>,
    token: Option<String>,
    client: Arc<Client>,
}

// The token stays out of logs.
impl fmt::Debug for LibsqlOptions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "LibsqlOptions {{ base: {:?} }}", self.base)
    }
}

fn client_config() -> ClientConfig {
    ClientConfig {
        connect_timeout: Duration::from_secs(5),
        head_timeout: Duration::from_secs(20),
        body_timeout: Duration::from_secs(20),
        user_agent: "til-libsql".to_string(),
        // Turso closes a connection that has rested for between four and five seconds (measured in December 2026).
        // A kept connection is used again only well inside that, so that one taken from the pool is not one that
        // the server is closing: a write that meets a closed connection fails, since it can't be sent twice.
        idle_timeout: Duration::from_secs(3),
        ..ClientConfig::default()
    }
}

impl LibsqlOptions {
    /// Reads `libsql://host`, `https://host`, `http://host:port` and their WebSocket spellings `wss://` and `ws://`,
    /// which this driver reaches over HTTP all the same. `?authToken=…` gives the token, as libSQL's own clients
    /// read it; `auth_token` sets it without putting it in a URL.
    pub fn from_url(url: &str) -> Result<LibsqlOptions, DbError> {
        let parsed = DbUrl::parse(url)?;
        let scheme = match parsed.scheme.to_ascii_lowercase().as_str() {
            "libsql" | "https" | "wss" => "https",
            "http" | "ws" => "http",
            other => return Err(DbError::usage(&format!("a libSQL URL starts with libsql://, https:// or http://, not {}://", other))),
        };
        let authority = match parsed.port {
            Some(port) => format!("{}:{}", parsed.host, port),
            None => parsed.host.clone(),
        };
        let client = if scheme == "https" {
            Client::with_system_anchors().map_err(|error| DbError::connection(&format!("cannot read the system's CA bundle: {}", error)))?
        } else {
            Client::new()
        };
        let token = parsed.option("authToken").filter(|token| !token.is_empty()).map(|token| token.to_string());
        Ok(LibsqlOptions {
            base: format!("{}://{}", scheme, authority),
            host: parsed.host.clone(),
            port: parsed.port,
            token,
            client: Arc::new(client.with_config(client_config())),
        })
    }

    /// The token sent as `Authorization: Bearer`.
    pub fn auth_token(mut self, token: &str) -> LibsqlOptions {
        self.token = if token.is_empty() { None } else { Some(token.to_string()) };
        self
    }

    pub fn open(&self) -> LibsqlConnection {
        LibsqlConnection { options: self.clone(), in_transaction: false, baton: None, stream_base: None }
    }

    /// A pool over this server. A connection holds no socket, so the size only bounds how many statements run at once.
    pub fn pool(self, max_connections: usize) -> Database {
        Database::new(self, PoolConfig { max_connections, ..PoolConfig::default() })
    }
}

impl Connect for LibsqlOptions {
    fn connect(&self) -> Result<Box<dyn Connection>, DbError> {
        Ok(Box::new(self.open()))
    }

    fn target(&self) -> DbTarget {
        DbTarget { host: Some(self.host.clone()), port: self.port, ..DbTarget::new("sqlite") }
    }
}

static SCHEMES: [&str; 5] = ["libsql", "https", "http", "wss", "ws"];

/// The driver for `libsql://` URLs, for `keratine_db::Drivers`.
#[derive(Clone, Copy, Debug, Default)]
pub struct LibsqlDriver;

impl Driver for LibsqlDriver {
    fn schemes(&self) -> &'static [&'static str] {
        &SCHEMES
    }

    fn connector(&self, url: &str) -> Result<Box<dyn Connect>, DbError> {
        Ok(Box::new(LibsqlOptions::from_url(url)?))
    }
}

/// One connection, which is a stream on the server while a transaction is open and nothing in between.
pub struct LibsqlConnection {
    options: LibsqlOptions,
    in_transaction: bool,
    /// The open stream's baton, which the server changes with each reply.
    baton: Option<String>,
    /// Where the open stream's next request goes, if the server named another base URL for it.
    stream_base: Option<String>,
}

fn starts_with_keyword(sql: &str, keyword: &str) -> bool {
    match sql.trim_start().get(..keyword.len()) {
        Some(start) => start.eq_ignore_ascii_case(keyword),
        None => false,
    }
}

/// A failure before anything of a response came: the kept connection was closed, or none could be made.
fn is_unanswered(error: &ClientError) -> bool {
    matches!(error, ClientError::Io(_))
}

fn shorten(text: &str) -> String {
    let mut short = String::new();
    for c in text.chars().take(200) {
        short.push(if c.is_control() { ' ' } else { c });
    }
    short
}

impl LibsqlConnection {
    fn forget_stream(&mut self) {
        self.in_transaction = false;
        self.baton = None;
        self.stream_base = None;
    }

    fn request(&self, body: &str) -> Result<Request, ClientError> {
        let base = self.stream_base.as_deref().unwrap_or(&self.options.base);
        let mut request = Request::post(&format!("{}/v2/pipeline", base))?.header("Content-Type", "application/json");
        if let Some(token) = &self.options.token {
            request = request.header("Authorization", &format!("Bearer {}", token));
        }
        Ok(request.text(body))
    }

    /// Sends `requests` as one pipeline, closing the stream after them unless a transaction is open, and returns the
    /// server's result for each. `again` says that the requests may be sent a second time.
    fn send(&mut self, mut requests: Vec<Json>, again: bool) -> Result<Vec<Json>, DbError> {
        let asked = requests.len();
        if !self.in_transaction {
            requests.push(wire::close());
        }
        let body = wire::pipeline(self.baton.as_deref(), requests).to_compact();
        let exchanged = self.exchange(&body, again && self.baton.is_none());
        let text = match exchanged {
            Ok(text) => text,
            Err(error) => {
                // What the stream held is lost with it.
                self.forget_stream();
                return Err(error);
            }
        };
        let reply = match wire::reply(&text) {
            Ok(reply) => reply,
            Err(error) => {
                self.forget_stream();
                return Err(error);
            }
        };
        if self.in_transaction {
            self.baton = reply.baton;
            if reply.base_url.is_some() {
                self.stream_base = reply.base_url;
            }
        } else {
            self.baton = None;
            self.stream_base = None;
        }
        let mut results = reply.results;
        if results.len() < asked {
            self.forget_stream();
            return Err(DbError::connection("the libSQL server answered fewer requests than were sent"));
        }
        results.truncate(asked);
        Ok(results)
    }

    fn exchange(&self, body: &str, again: bool) -> Result<String, DbError> {
        let failed = |error: ClientError| DbError::connection(&format!("cannot reach the libSQL server at {}: {}", self.options.base, error));
        let request = self.request(body).map_err(failed)?;
        let response = match self.options.client.send(&request) {
            Ok(response) => response,
            Err(error) if again && is_unanswered(&error) => self.options.client.send(&request).map_err(failed)?,
            Err(error) => return Err(failed(error)),
        };
        let text = match response.text() {
            Ok(text) => text,
            Err(_) => return Err(DbError::connection("the libSQL server's reply is not UTF-8")),
        };
        if response.status() != 200 {
            return Err(DbError::connection(&format!("the libSQL server answered {} {}: {}", response.status(), response.reason(), shorten(text))));
        }
        Ok(text.to_string())
    }

    /// Runs one statement and reads its result.
    fn run(&mut self, sql: &str, params: &[Value], want_rows: bool) -> Result<wire::Outcome, DbError> {
        // A SELECT changes nothing, so it can be sent again over a new connection.
        let again = starts_with_keyword(sql, "SELECT");
        let results = self.send(vec![wire::execute(sql, params, want_rows)], again)?;
        match results.first() {
            Some(result) => wire::outcome(wire::response_of(result)?),
            None => Err(DbError::connection("the libSQL server answered nothing")),
        }
    }

    /// Ends the transaction with `sql`, and the stream with it.
    fn end(&mut self, sql: &str) -> Result<(), DbError> {
        if self.baton.is_none() {
            // The stream is gone, and the server rolled back what it held.
            let was_open = self.in_transaction;
            self.forget_stream();
            return if was_open && sql == "COMMIT" { Err(DbError::connection("the transaction's stream was lost before COMMIT")) } else { Ok(()) };
        }
        self.in_transaction = false;
        let sent = self.send(vec![wire::execute(sql, &[], false)], false);
        self.forget_stream();
        match sent?.first() {
            Some(result) => wire::response_of(result).map(|_| ()),
            None => Err(DbError::connection("the libSQL server answered nothing")),
        }
    }
}

impl Connection for LibsqlConnection {
    fn execute(&mut self, sql: &str, params: &[Value]) -> Result<u64, DbError> {
        Ok(self.run(sql, params, false)?.affected)
    }

    fn query(&mut self, sql: &str, params: &[Value]) -> Result<Vec<Row>, DbError> {
        Ok(self.run(sql, params, true)?.into_rows())
    }

    fn execute_batch(&mut self, sql: &str) -> Result<(), DbError> {
        let results = self.send(vec![wire::sequence(sql)], false)?;
        match results.first() {
            Some(result) => wire::response_of(result).map(|_| ()),
            None => Err(DbError::connection("the libSQL server answered nothing")),
        }
    }

    /// The key is the row id that the server reports with the INSERT's result, whatever `key` names, as SQLite's is.
    fn insert(&mut self, sql: &str, params: &[Value], _key: &str) -> Result<i64, DbError> {
        if !starts_with_keyword(sql, "INSERT") && !starts_with_keyword(sql, "REPLACE") {
            return Err(DbError::usage("insert takes an INSERT or a REPLACE, whose new row has the key"));
        }
        let outcome = self.run(sql, params, false)?;
        if outcome.affected == 0 {
            return Err(DbError::statement("the INSERT added no row"));
        }
        outcome.last_insert_rowid.ok_or_else(|| DbError::statement("the INSERT generated no key"))
    }

    /// SQLite runs every transaction as serializable, so each isolation level is already met. A read-only one is
    /// refused: the server takes `BEGIN TRANSACTION READONLY` but still runs the changes inside it, and it has no
    /// `PRAGMA query_only`, so nothing here could hold a transaction to what was asked.
    fn begin(&mut self, options: &TransactionOptions) -> Result<(), DbError> {
        if self.in_transaction {
            return Err(DbError::usage("this connection already has a transaction open"));
        }
        if options.read_only {
            return Err(DbError::usage("a libSQL server over HTTP has no read-only transaction that it enforces"));
        }
        let sql = "BEGIN";
        self.in_transaction = true;
        let begun = match self.send(vec![wire::execute(sql, &[], false)], false) {
            Ok(results) => match results.first() {
                Some(result) => wire::response_of(result).map(|_| ()),
                None => Err(DbError::connection("the libSQL server answered nothing")),
            },
            Err(error) => Err(error),
        };
        if begun.is_err() || self.baton.is_none() {
            let lost = self.baton.is_none() && begun.is_ok();
            self.forget_stream();
            if lost {
                return Err(DbError::connection("the libSQL server kept no stream open for the transaction"));
            }
        }
        begun
    }

    fn commit(&mut self) -> Result<(), DbError> {
        self.end("COMMIT")
    }

    fn rollback(&mut self) -> Result<(), DbError> {
        self.end("ROLLBACK")
    }
}

#[cfg(test)]
mod tests;
