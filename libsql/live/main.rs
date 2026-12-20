//! The driver against a real libSQL server: `live_check URL [TOKEN]`.
//!
//! It creates a table `til_libsql_check`, uses it and drops it, so give it a scratch database, such as
//! `docker run -p 127.0.0.1:8099:8080 ghcr.io/tursodatabase/libsql-server:latest` at `http://127.0.0.1:8099`.

use keratine_db::{params, Database, DbError, ErrorKind, TransactionOptions};
use til_libsql::LibsqlOptions;

fn check(name: &str, passed: bool) -> Result<(), DbError> {
    if passed {
        println!("ok   {}", name);
        Ok(())
    } else {
        println!("FAIL {}", name);
        Err(DbError::statement(name))
    }
}

fn count(db: &Database) -> Result<i64, DbError> {
    match db.query_one("SELECT COUNT(*) AS n FROM til_libsql_check", params![])? {
        Some(row) => row.get("n"),
        None => Err(DbError::statement("COUNT returned no row")),
    }
}

fn run(db: &Database) -> Result<(), DbError> {
    db.execute_batch(
        "DROP TABLE IF EXISTS til_libsql_check; \
         CREATE TABLE til_libsql_check (id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL UNIQUE, big INTEGER, ratio REAL, data BLOB, note TEXT)",
    )?;

    let id = db.insert(
        "INSERT INTO til_libsql_check (name, big, ratio, data, note) VALUES (?, ?, ?, ?, ?)",
        params!["첫 줄 \"quoted\" \n second", i64::MIN, 0.1f64, vec![0u8, 1, 2, 255], None::<String>],
        "id",
    )?;
    check("insert returns the new row's id", id == 1)?;

    let row = db.query_one("SELECT * FROM til_libsql_check WHERE id = ?", params![id])?.ok_or_else(|| DbError::statement("no row"))?;
    check("text comes back as it went", row.get::<String>("name")? == "첫 줄 \"quoted\" \n second")?;
    check("all 64 bits of an integer arrive", row.get::<i64>("big")? == i64::MIN)?;
    check("a float arrives", row.get::<f64>("ratio")? == 0.1)?;
    check("a blob arrives", row.get::<Vec<u8>>("data")? == vec![0u8, 1, 2, 255])?;
    check("NULL arrives", row.get::<Option<String>>("note")?.is_none())?;

    let returned = db.query_one("INSERT INTO til_libsql_check (name) VALUES (?) RETURNING id, name", params!["second"])?;
    let returned_id = match returned {
        Some(row) => row.get::<i64>("id")?,
        None => 0,
    };
    check("RETURNING gives the stored row", returned_id == 2)?;

    let changed = db.execute("UPDATE til_libsql_check SET note = ? WHERE id > ?", params!["seen", 0])?;
    check("execute counts the rows it changed", changed == 2)?;

    let twice = db.execute("INSERT INTO til_libsql_check (name) VALUES (?)", params!["second"]);
    check("a duplicate is a unique violation", matches!(&twice, Err(error) if error.kind() == ErrorKind::UniqueViolation))?;

    let wrong = db.query("SELECT nothing FROM nowhere", params![]);
    check("bad SQL is a statement error", matches!(&wrong, Err(error) if error.kind() == ErrorKind::Statement))?;

    let two = db.execute("DELETE FROM til_libsql_check WHERE id = 99; DELETE FROM til_libsql_check", params![]);
    check("execute refuses a second statement", two.is_err() && count(db)? == 2)?;

    db.transaction(|tx| {
        tx.execute("INSERT INTO til_libsql_check (name) VALUES (?)", params!["in a transaction"])?;
        tx.execute("INSERT INTO til_libsql_check (name) VALUES (?)", params!["and another"])?;
        Ok::<(), DbError>(())
    })?;
    check("a transaction commits", count(db)? == 4)?;

    let undone: Result<(), DbError> = db.transaction(|tx| {
        tx.execute("DELETE FROM til_libsql_check", params![])?;
        Err(DbError::statement("changed my mind"))
    });
    check("a transaction rolls back", undone.is_err() && count(db)? == 4)?;

    db.transaction(|tx| {
        tx.execute("INSERT INTO til_libsql_check (name) VALUES (?)", params!["outer"])?;
        let inner: Result<u64, DbError> = tx.transaction(|inner| {
            inner.execute("INSERT INTO til_libsql_check (name) VALUES (?)", params!["inner"])?;
            Err(DbError::statement("only the inner one"))
        });
        check("the savepoint's error comes back", inner.is_err())?;
        Ok::<(), DbError>(())
    })?;
    check("a savepoint undoes only its own statements", count(db)? == 5)?;

    let refused = db.transaction_with(TransactionOptions::new().read_only(), |tx| tx.execute("DELETE FROM til_libsql_check", params![]));
    check("a read-only transaction is refused before it starts", matches!(&refused, Err(error) if error.kind() == ErrorKind::Usage) && count(db)? == 5)?;

    let names: Vec<String> = db.query_map("SELECT name FROM til_libsql_check ORDER BY id DESC LIMIT 2", params![], |row| row.get("name"))?;
    check("rows come in order", names == vec!["outer".to_string(), "and another".to_string()])?;

    db.execute_batch("DROP TABLE til_libsql_check")?;
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let url = match args.first() {
        Some(url) => url.clone(),
        None => {
            eprintln!("usage: live_check URL [TOKEN]");
            std::process::exit(2);
        }
    };
    let options = match LibsqlOptions::from_url(&url) {
        Ok(options) => options.auth_token(args.get(1).map(|token| token.as_str()).unwrap_or("")),
        Err(error) => {
            eprintln!("{}", error);
            std::process::exit(2);
        }
    };
    match run(&options.pool(2)) {
        Ok(()) => println!("all checks passed"),
        Err(error) => {
            eprintln!("failed: {}", error);
            std::process::exit(1);
        }
    }
}
