//! The JSON of Hrana over HTTP: the requests of a pipeline, and what the server answers to each.
//!
//! Everything here reads what a server sent, so nothing indexes or unwraps: a reply that is not what the protocol
//! says becomes a `Connection` error.

use std::sync::Arc;

use kera_json::Json;
use keratine_db::{DbError, ErrorKind, Row, Value};

use crate::base64;

/// One `execute` request: a statement and its positional arguments.
pub fn execute(sql: &str, params: &[Value], want_rows: bool) -> Json {
    let mut args = Vec::with_capacity(params.len());
    for param in params {
        args.push(argument(param));
    }
    let statement = Json::object().with("sql", sql).with("args", Json::Array(args)).with("want_rows", want_rows);
    Json::object().with("type", "execute").with("stmt", statement)
}

/// One `sequence` request: a script of statements with no arguments, whose rows are dropped.
pub fn sequence(sql: &str) -> Json {
    Json::object().with("type", "sequence").with("sql", sql)
}

pub fn close() -> Json {
    Json::object().with("type", "close")
}

/// The body of a pipeline request. Without a baton it opens a stream; with one it goes on in that stream.
pub fn pipeline(baton: Option<&str>, requests: Vec<Json>) -> Json {
    let baton = match baton {
        Some(baton) => Json::Str(baton.to_string()),
        None => Json::Null,
    };
    Json::object().with("baton", baton).with("requests", Json::Array(requests))
}

/// An integer goes as text, since a JSON number in another implementation may be a double.
fn argument(value: &Value) -> Json {
    match value {
        Value::Null => Json::object().with("type", "null"),
        Value::Int(number) => Json::object().with("type", "integer").with("value", number.to_string()),
        Value::Float(number) => Json::object().with("type", "float").with("value", *number),
        Value::Text(text) => Json::object().with("type", "text").with("value", text.as_str()),
        Value::Blob(bytes) => Json::object().with("type", "blob").with("base64", base64::encode(bytes)),
    }
}

/// What one statement gave back.
pub struct Outcome {
    pub columns: Arc<Vec<String>>,
    pub rows: Vec<Vec<Value>>,
    pub affected: u64,
    pub last_insert_rowid: Option<i64>,
}

impl Outcome {
    pub fn into_rows(self) -> Vec<Row> {
        let columns = self.columns;
        let mut rows = Vec::with_capacity(self.rows.len());
        for values in self.rows {
            rows.push(Row::new(columns.clone(), values));
        }
        rows
    }
}

/// A whole reply: the stream's baton, if the server kept the stream open, and one result for each request.
pub struct Reply {
    pub baton: Option<String>,
    pub base_url: Option<String>,
    pub results: Vec<Json>,
}

fn malformed(what: &str) -> DbError {
    DbError::connection(&format!("the libSQL server's reply is not Hrana's: {}", what))
}

pub fn reply(text: &str) -> Result<Reply, DbError> {
    let json = Json::parse(text).map_err(|error| malformed(&error.to_string()))?;
    let results = match json.get("results").and_then(|results| results.as_array()) {
        Some(results) => results.clone(),
        None => return Err(malformed("it has no results")),
    };
    let baton = json.get("baton").and_then(|baton| baton.as_str()).map(|baton| baton.to_string());
    let base_url = json.get("base_url").and_then(|url| url.as_str()).map(|url| url.to_string());
    Ok(Reply { baton, base_url, results })
}

/// The response inside one result, or the error that the server gave for that request.
pub fn response_of(result: &Json) -> Result<&Json, DbError> {
    match result.get("type").and_then(|kind| kind.as_str()) {
        Some("ok") => result.get("response").ok_or_else(|| malformed("an ok result has no response")),
        Some("error") => Err(server_error(result.get("error"))),
        _ => Err(malformed("a result is neither ok nor error")),
    }
}

fn server_error(error: Option<&Json>) -> DbError {
    let message = error.and_then(|error| error.get("message")).and_then(|message| message.as_str()).unwrap_or("the statement failed");
    let code = error.and_then(|error| error.get("code")).and_then(|code| code.as_str()).unwrap_or("");
    if code.is_empty() {
        DbError::new(kind_of(code, message), message)
    } else {
        DbError::new(kind_of(code, message), &format!("{} ({})", message, code))
    }
}

/// libSQL names SQLite's result codes, as `SQLITE_CONSTRAINT`. A server may give the extended code, such as
/// `SQLITE_CONSTRAINT_UNIQUE`, or only the primary one, and then SQLite's message says which constraint it was.
pub fn kind_of(code: &str, message: &str) -> ErrorKind {
    if code == "SQLITE_CONSTRAINT_UNIQUE" || code == "SQLITE_CONSTRAINT_PRIMARYKEY" {
        ErrorKind::UniqueViolation
    } else if code == "SQLITE_CONSTRAINT_FOREIGNKEY" {
        ErrorKind::ForeignKeyViolation
    } else if code == "SQLITE_CONSTRAINT" && (message.contains("UNIQUE constraint failed") || message.contains("PRIMARY KEY constraint failed")) {
        ErrorKind::UniqueViolation
    } else if code == "SQLITE_CONSTRAINT" && message.contains("FOREIGN KEY constraint failed") {
        ErrorKind::ForeignKeyViolation
    } else if code.starts_with("SQLITE_BUSY") || code.starts_with("SQLITE_LOCKED") {
        ErrorKind::Concurrency
    } else if code.starts_with("SQLITE_CANTOPEN") || code.starts_with("SQLITE_NOTADB") || code.starts_with("SQLITE_IOERR") {
        ErrorKind::Connection
    } else {
        ErrorKind::Statement
    }
}

/// The result of an `execute` request.
pub fn outcome(response: &Json) -> Result<Outcome, DbError> {
    let result = response.get("result").ok_or_else(|| malformed("an execute response has no result"))?;
    let mut columns = Vec::new();
    if let Some(cols) = result.get("cols").and_then(|cols| cols.as_array()) {
        for col in cols {
            columns.push(col.get("name").and_then(|name| name.as_str()).unwrap_or("").to_string());
        }
    }
    let mut rows = Vec::new();
    if let Some(sent) = result.get("rows").and_then(|rows| rows.as_array()) {
        for row in sent {
            let cells = row.as_array().ok_or_else(|| malformed("a row is not an array"))?;
            let mut values = Vec::with_capacity(columns.len());
            for cell in cells {
                values.push(value(cell)?);
            }
            if values.len() != columns.len() {
                return Err(malformed("a row has another number of values than the result has columns"));
            }
            rows.push(values);
        }
    }
    let affected = result.get("affected_row_count").and_then(integer).filter(|count| *count >= 0).unwrap_or(0) as u64;
    let last_insert_rowid = result.get("last_insert_rowid").and_then(integer);
    Ok(Outcome { columns: Arc::new(columns), rows, affected, last_insert_rowid })
}

/// An integer that came as a JSON number or as text.
fn integer(json: &Json) -> Option<i64> {
    match json {
        Json::Int(number) => Some(*number),
        Json::Str(text) => text.parse::<i64>().ok(),
        _ => None,
    }
}

fn value(cell: &Json) -> Result<Value, DbError> {
    let kind = cell.get("type").and_then(|kind| kind.as_str()).unwrap_or("");
    let held = cell.get("value");
    match kind {
        "null" => Ok(Value::Null),
        "integer" => match held.and_then(integer) {
            Some(number) => Ok(Value::Int(number)),
            None => Err(malformed("an integer value is not one")),
        },
        "float" => match held {
            Some(Json::Float(number)) => Ok(Value::Float(*number)),
            Some(Json::Int(number)) => Ok(Value::Float(*number as f64)),
            _ => Err(malformed("a float value is not a number")),
        },
        "text" => match held.and_then(|text| text.as_str()) {
            Some(text) => Ok(Value::Text(text.to_string())),
            None => Err(malformed("a text value is not a string")),
        },
        "blob" => match cell.get("base64").and_then(|text| text.as_str()).and_then(base64::decode) {
            Some(bytes) => Ok(Value::Blob(bytes)),
            None => Err(malformed("a blob value is not base64")),
        },
        _ => Err(malformed("a value has a type that Hrana does not name")),
    }
}
