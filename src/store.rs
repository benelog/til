//! The entries, in one table of an SQLite or a libSQL database.

use keratine_db::{params, Database, DbError, Row};

/// One thing learned today.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub id: i64,
    pub title: String,
    /// Markdown, as it was written.
    pub body: String,
    /// RFC 3339 in UTC, as `clock::Instant::to_rfc3339` writes it.
    pub created_at: String,
    pub updated_at: String,
}

const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS entries (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    title      TEXT NOT NULL DEFAULT '',
    body       TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_entries_created_at ON entries (created_at DESC)";

const COLUMNS: &str = "id, title, body, created_at, updated_at";

fn entry_from_row(row: &Row) -> Result<Entry, DbError> {
    Ok(Entry { id: row.get("id")?, title: row.get("title")?, body: row.get("body")?, created_at: row.get("created_at")?, updated_at: row.get("updated_at")? })
}

fn one(row: Option<Row>) -> Result<Option<Entry>, DbError> {
    match row {
        Some(row) => Ok(Some(entry_from_row(&row)?)),
        None => Ok(None),
    }
}

#[derive(Clone)]
pub struct Store {
    db: Database,
}

impl Store {
    /// The store over `db`, whose table it creates if it is missing. This is the first statement that the program
    /// runs, so a database that can't be reached fails here, at startup.
    pub fn open(db: Database) -> Result<Store, DbError> {
        db.execute_batch(SCHEMA)?;
        Ok(Store { db })
    }

    /// Every entry, the newest first.
    pub fn list(&self) -> Result<Vec<Entry>, DbError> {
        self.db.query_map(&format!("SELECT {} FROM entries ORDER BY created_at DESC, id DESC", COLUMNS), params![], entry_from_row)
    }

    pub fn get(&self, id: i64) -> Result<Option<Entry>, DbError> {
        one(self.db.query_one(&format!("SELECT {} FROM entries WHERE id = ?", COLUMNS), params![id])?)
    }

    /// RETURNING gives the stored row back, which saves the round trip of reading it again.
    pub fn create(&self, title: &str, body: &str, now: &str) -> Result<Entry, DbError> {
        let sql = format!("INSERT INTO entries (title, body, created_at, updated_at) VALUES (?, ?, ?, ?) RETURNING {}", COLUMNS);
        match one(self.db.query_one(&sql, params![title, body, now, now])?)? {
            Some(entry) => Ok(entry),
            None => Err(DbError::statement("the INSERT returned no row")),
        }
    }

    /// The entry as it is after the change, or `None` if there is no such entry.
    pub fn update(&self, id: i64, title: &str, body: &str, now: &str) -> Result<Option<Entry>, DbError> {
        let sql = format!("UPDATE entries SET title = ?, body = ?, updated_at = ? WHERE id = ? RETURNING {}", COLUMNS);
        one(self.db.query_one(&sql, params![title, body, now, id])?)
    }

    /// Whether there was such an entry.
    pub fn delete(&self, id: i64) -> Result<bool, DbError> {
        Ok(self.db.execute("DELETE FROM entries WHERE id = ?", params![id])? > 0)
    }
}
