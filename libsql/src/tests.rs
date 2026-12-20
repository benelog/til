use keratine_db::{Connect, ErrorKind, Value};

use crate::{base64, wire, LibsqlOptions};

#[test]
fn base64_round_trips_every_length() {
    let bytes: Vec<u8> = (0u8..=255).collect();
    for length in 0..bytes.len() {
        let encoded = base64::encode(&bytes[..length]);
        assert!(!encoded.contains('='));
        assert_eq!(base64::decode(&encoded).unwrap(), &bytes[..length]);
    }
    assert_eq!(base64::encode(b"hello"), "aGVsbG8");
    assert_eq!(base64::decode("aGVsbG8=").unwrap(), b"hello");
    assert_eq!(base64::decode("aGVsbG8").unwrap(), b"hello");
    assert!(base64::decode("a").is_none());
    assert!(base64::decode("a*bc").is_none());
}

#[test]
fn a_pipeline_carries_each_kind_of_argument() {
    let params = [Value::Null, Value::Int(-9007199254740993), Value::Float(1.5), Value::Text("a \"b\"".to_string()), Value::Blob(vec![0, 255])];
    let body = wire::pipeline(None, vec![wire::execute("SELECT ?", &params, true), wire::close()]).to_compact();
    assert_eq!(
        body,
        "{\"baton\":null,\"requests\":[{\"type\":\"execute\",\"stmt\":{\"sql\":\"SELECT ?\",\"args\":[{\"type\":\"null\"},\
         {\"type\":\"integer\",\"value\":\"-9007199254740993\"},{\"type\":\"float\",\"value\":1.5},\
         {\"type\":\"text\",\"value\":\"a \\\"b\\\"\"},{\"type\":\"blob\",\"base64\":\"AP8\"}],\"want_rows\":true}},{\"type\":\"close\"}]}"
    );
    let next = wire::pipeline(Some("abc"), vec![wire::sequence("BEGIN")]).to_compact();
    assert_eq!(next, "{\"baton\":\"abc\",\"requests\":[{\"type\":\"sequence\",\"sql\":\"BEGIN\"}]}");
}

// What Turso answered to a SELECT, shortened.
const REPLY: &str = "{\"baton\":null,\"base_url\":null,\"results\":[{\"type\":\"ok\",\"response\":{\"type\":\"execute\",\"result\":{\
    \"cols\":[{\"name\":\"id\",\"decltype\":\"INTEGER\"},{\"name\":\"title\",\"decltype\":\"TEXT\"},{\"name\":\"score\",\"decltype\":null},\
    {\"name\":\"data\",\"decltype\":\"BLOB\"},{\"name\":\"gone\",\"decltype\":null}],\
    \"rows\":[[{\"type\":\"integer\",\"value\":\"22\"},{\"type\":\"text\",\"value\":\"한글\"},{\"type\":\"float\",\"value\":0.25},\
    {\"type\":\"blob\",\"base64\":\"AP8\"},{\"type\":\"null\"}]],\
    \"affected_row_count\":0,\"last_insert_rowid\":null,\"replication_index\":null,\"rows_read\":1,\"rows_written\":0,\"query_duration_ms\":0.1}}},\
    {\"type\":\"ok\",\"response\":{\"type\":\"close\"}}]}";

#[test]
fn a_reply_becomes_rows() {
    let reply = wire::reply(REPLY).unwrap();
    assert!(reply.baton.is_none());
    assert_eq!(reply.results.len(), 2);
    let rows = wire::outcome(wire::response_of(&reply.results[0]).unwrap()).unwrap().into_rows();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].get::<i64>("id").unwrap(), 22);
    assert_eq!(rows[0].get::<String>("title").unwrap(), "한글");
    assert_eq!(rows[0].get::<f64>("score").unwrap(), 0.25);
    assert_eq!(rows[0].get::<Vec<u8>>("data").unwrap(), vec![0, 255]);
    assert_eq!(rows[0].get::<Option<String>>("gone").unwrap(), None);
}

#[test]
fn a_write_reports_its_rows_and_its_key() {
    let text = "{\"baton\":\"next\",\"base_url\":null,\"results\":[{\"type\":\"ok\",\"response\":{\"type\":\"execute\",\"result\":{\
        \"cols\":[],\"rows\":[],\"affected_row_count\":1,\"last_insert_rowid\":\"9223372036854775807\"}}}]}";
    let reply = wire::reply(text).unwrap();
    assert_eq!(reply.baton.as_deref(), Some("next"));
    let outcome = wire::outcome(wire::response_of(&reply.results[0]).unwrap()).unwrap();
    assert_eq!(outcome.affected, 1);
    assert_eq!(outcome.last_insert_rowid, Some(i64::MAX));
}

#[test]
fn a_server_error_has_a_kind() {
    let text = "{\"baton\":null,\"base_url\":null,\"results\":[{\"type\":\"error\",\"error\":{\"message\":\"UNIQUE constraint failed: t.name\",\
        \"code\":\"SQLITE_CONSTRAINT_UNIQUE\"}}]}";
    let reply = wire::reply(text).unwrap();
    let error = wire::response_of(&reply.results[0]).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::UniqueViolation);
    assert!(error.message().contains("UNIQUE constraint failed"));
    assert_eq!(wire::kind_of("SQLITE_CONSTRAINT_PRIMARYKEY", ""), ErrorKind::UniqueViolation);
    assert_eq!(wire::kind_of("SQLITE_CONSTRAINT_FOREIGNKEY", ""), ErrorKind::ForeignKeyViolation);
    // sqld gives the primary code alone, and SQLite's message tells the constraints apart.
    assert_eq!(wire::kind_of("SQLITE_CONSTRAINT", "SQLite error: UNIQUE constraint failed: u.name"), ErrorKind::UniqueViolation);
    assert_eq!(wire::kind_of("SQLITE_CONSTRAINT", "SQLite error: FOREIGN KEY constraint failed"), ErrorKind::ForeignKeyViolation);
    assert_eq!(wire::kind_of("SQLITE_CONSTRAINT", "SQLite error: NOT NULL constraint failed: u.name"), ErrorKind::Statement);
    assert_eq!(wire::kind_of("SQLITE_BUSY_SNAPSHOT", ""), ErrorKind::Concurrency);
    assert_eq!(wire::kind_of("SQL_PARSE_ERROR", "UNIQUE constraint failed"), ErrorKind::Statement);
}

#[test]
fn a_malformed_reply_is_an_error_and_not_a_panic() {
    for text in ["", "[]", "{}", "{\"results\":3}", "{\"results\":[{}]}", "{\"results\":[{\"type\":\"ok\"}]}"] {
        let failed = match wire::reply(text) {
            Ok(reply) => match reply.results.first() {
                Some(result) => wire::response_of(result).and_then(wire::outcome).is_err(),
                None => true,
            },
            Err(error) => error.kind() == ErrorKind::Connection,
        };
        assert!(failed, "{}", text);
    }
    let short_row = "{\"results\":[{\"type\":\"ok\",\"response\":{\"result\":{\"cols\":[{\"name\":\"a\"},{\"name\":\"b\"}],\"rows\":[[{\"type\":\"null\"}]]}}}]}";
    let reply = wire::reply(short_row).unwrap();
    assert!(wire::outcome(wire::response_of(&reply.results[0]).unwrap()).is_err());
}

#[test]
fn urls_name_the_server() {
    let options = LibsqlOptions::from_url("http://127.0.0.1:8099").unwrap();
    assert_eq!(options.base, "http://127.0.0.1:8099");
    let target = options.target();
    assert_eq!(target.system, "sqlite");
    assert_eq!(target.host.as_deref(), Some("127.0.0.1"));
    assert_eq!(target.port, Some(8099));
    let with_token = LibsqlOptions::from_url("ws://db.local/?authToken=abc.def").unwrap();
    assert_eq!(with_token.base, "http://db.local");
    assert_eq!(with_token.token.as_deref(), Some("abc.def"));
    assert_eq!(format!("{:?}", with_token), "LibsqlOptions { base: \"http://db.local\" }");
    assert!(LibsqlOptions::from_url("postgres://db.local/x").is_err());
    assert!(LibsqlOptions::from_url("til.db").is_err());
}
