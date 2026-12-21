use keratine::{App, Method, Request};
use keratine_sqlite::SqliteOptions;
use keratine_static::StaticFiles;
use keratine_test::TestClient;

use crate::auth::{base64_url, client_ip, Auth, AuthSettings, SESSION_COOKIE};
use crate::clock;
use crate::routes::{self, Context};
use crate::store::Store;

const PASSWORD: &str = "correct-horse";

fn auth_with(epoch: &str) -> Auth {
    Auth::new(&AuthSettings { password: PASSWORD.to_string(), session_secret: "test-secret".to_string(), session_epoch: epoch.to_string(), secure_cookies: false })
        .unwrap()
}

fn store() -> Store {
    Store::open(SqliteOptions::memory().pool(1)).unwrap()
}

fn app() -> App {
    let log = kera_log::Logger::builder().build();
    routes::build(Context { store: store(), auth: auth_with(""), zone: clock::zone("Asia/Seoul").unwrap(), files: StaticFiles::new(til_static::files()), log })
}

fn logged_in<'a>(app: &'a App) -> TestClient<'a> {
    let mut client = TestClient::new(app);
    client.post_form("/login", &[("password", PASSWORD)]).assert_status(303).assert_header("Location", "/");
    client
}

fn with_cookie(value: &str) -> Request {
    Request::new(Method::Get, "/").with_header("Cookie", &format!("{}={}", SESSION_COOKIE, value))
}

fn issued(auth: &Auth) -> String {
    let response = auth.issue(keratine::Response::text("ok"));
    let cookie = response.header("Set-Cookie").unwrap().to_string();
    let value = cookie.split(';').next().unwrap().split_once('=').unwrap().1;
    value.to_string()
}

// --- the session cookie ---

#[test]
fn an_issued_cookie_is_accepted() {
    let auth = auth_with("");
    assert!(auth.logged_in(&with_cookie(&issued(&auth))));
    assert!(!auth.logged_in(&Request::new(Method::Get, "/")));
}

// Raising SESSION_EPOCH is the one way to take a leaked cookie back, so it has to end every session.
#[test]
fn another_epoch_ends_every_session() {
    let old = auth_with("1");
    let cookie = issued(&old);
    assert!(old.logged_in(&with_cookie(&cookie)));
    assert!(!auth_with("2").logged_in(&with_cookie(&cookie)));
}

#[test]
fn a_changed_expiry_is_refused() {
    let auth = auth_with("");
    let cookie = issued(&auth);
    let (_, signature) = cookie.split_once('.').unwrap();
    assert!(!auth.logged_in(&with_cookie(&format!("99999999999.{}", signature))));
    assert!(!auth.logged_in(&with_cookie("99999999999")));
    assert!(!auth.logged_in(&with_cookie("")));
    assert!(!auth.logged_in(&with_cookie(".")));
}

// The cookie is the one that the Go version issued: HMAC-SHA-256 over epoch, NUL and expiry, as Python computed it.
#[test]
fn a_cookie_of_the_go_version_is_still_valid() {
    let auth = auth_with("1");
    assert!(auth.logged_in(&with_cookie("4102444800.QCstIHaHD6KSyEqXpHhVYjI6ov36dZBTDf5rOqDuxm4")));
    // Signed, but expired in 2001.
    assert!(!auth.logged_in(&with_cookie("1000000000.kMM7AkpzKfS2Hw-rbaKqEpcBMvnXRjGtalIFBhFuUAs")));
}

#[test]
fn base64_url_has_no_padding() {
    assert_eq!(base64_url(b""), "");
    assert_eq!(base64_url(b"f"), "Zg");
    assert_eq!(base64_url(b"fo"), "Zm8");
    assert_eq!(base64_url(b"foo"), "Zm9v");
    assert_eq!(base64_url(&[0xfb, 0xff, 0xfe]), "-__-");
}

#[test]
fn only_the_password_passes() {
    let auth = auth_with("");
    assert!(auth.check(PASSWORD));
    for wrong in ["", "correct-hors", "correct-horse ", "CORRECT-HORSE"] {
        assert!(!auth.check(wrong), "{}", wrong);
    }
    assert!(Auth::new(&AuthSettings { password: String::new(), session_secret: String::new(), session_epoch: String::new(), secure_cookies: true }).is_err());
}

// A client can put anything in front, but the last entry is the one that the front end appended.
#[test]
fn the_client_address_is_the_last_forwarded_one() {
    let spoofed = Request::new(Method::Post, "/login").with_header("X-Forwarded-For", "1.1.1.1, 2.2.2.2 , 203.0.113.9");
    assert_eq!(client_ip(&spoofed), "203.0.113.9");
    let single = Request::new(Method::Post, "/login").with_header("X-Forwarded-For", "203.0.113.9");
    assert_eq!(client_ip(&single), "203.0.113.9");
    assert_eq!(client_ip(&Request::new(Method::Post, "/login")), "");
}

// --- the store ---

#[test]
fn the_store_creates_reads_changes_and_deletes() {
    let store = store();
    assert!(store.list().unwrap().is_empty());
    let created = store.create("제목", "본문 *강조*", "2026-08-22T03:34:57.168873093Z").unwrap();
    assert_eq!(created.id, 1);
    assert_eq!(created.title, "제목");
    assert_eq!(created.created_at, created.updated_at);
    assert_eq!(store.get(1).unwrap(), Some(created.clone()));

    let updated = store.update(1, "새 제목", "새 본문", "2026-08-22T21:56:30.511299994Z").unwrap().unwrap();
    assert_eq!(updated.title, "새 제목");
    assert_eq!(updated.created_at, "2026-08-22T03:34:57.168873093Z");
    assert_eq!(updated.updated_at, "2026-08-22T21:56:30.511299994Z");

    assert!(store.delete(1).unwrap());
    assert!(store.list().unwrap().is_empty());
}

#[test]
fn the_store_says_when_there_is_no_such_entry() {
    let store = store();
    assert_eq!(store.get(7).unwrap(), None);
    assert_eq!(store.update(7, "a", "b", "2026-08-22T03:34:57Z").unwrap(), None);
    assert!(!store.delete(7).unwrap());
}

#[test]
fn the_newest_entry_comes_first() {
    let store = store();
    store.create("first", "", "2026-08-22T03:34:57.1Z").unwrap();
    store.create("third", "", "2026-08-24T03:34:57.1Z").unwrap();
    store.create("second", "", "2026-08-23T03:34:57.1Z").unwrap();
    store.create("same time, later id", "", "2026-08-24T03:34:57.1Z").unwrap();
    let titles: Vec<String> = store.list().unwrap().into_iter().map(|entry| entry.title).collect();
    assert_eq!(titles, vec!["same time, later id", "third", "second", "first"]);
}

// --- the pages ---

#[test]
fn anyone_reads_and_nobody_writes_without_a_session() {
    let app = app();
    let mut client = TestClient::new(&app);
    let index = client.get("/");
    index.assert_status(200).assert_header("Cache-Control", "no-store").assert_contains("<div id=\"entries\"></div>").assert_contains("로그인</a> 후 작성할 수 있습니다.");
    assert!(!index.text().contains("id=\"new-form\""));

    client.post_form("/entries", &[("title", "x"), ("body", "y")]).assert_status(303).assert_header("Location", "/login");
    client.get("/entries/1/edit").assert_status(303);
    client.post_form("/preview", &[("body", "y")]).assert_status(303);
    client.delete("/entries/1").assert_status(303);
    client.get("/").assert_contains("<div id=\"entries\"></div>");
}

// htmx would swap a redirect's page into the entry, so it is told to go to the login itself.
#[test]
fn htmx_is_sent_to_the_login_by_a_header() {
    let app = app();
    let mut client = TestClient::new(&app).with_header("HX-Request", "true");
    let refused = client.post_form("/entries", &[("title", "x")]);
    refused.assert_status(401).assert_header("HX-Redirect", "/login").assert_header("Cache-Control", "no-store");
    assert_eq!(refused.text(), "");
}

#[test]
fn a_wrong_password_is_refused_and_a_right_one_starts_a_session() {
    let app = app();
    let mut client = TestClient::new(&app);
    client.get("/login").assert_status(200).assert_contains("name=\"password\"");
    client.post_form("/login", &[("password", "wrong")]).assert_status(401).assert_contains("비밀번호가 맞지 않습니다.");
    assert!(client.cookie(SESSION_COOKIE).is_none());

    let entered = client.post_form("/login", &[("password", PASSWORD)]);
    entered.assert_status(303).assert_header("Location", "/");
    let cookie = entered.header("Set-Cookie").unwrap();
    assert!(cookie.contains("HttpOnly") && cookie.contains("SameSite=Lax") && cookie.contains("Path=/") && cookie.contains("Max-Age=2592000"), "{}", cookie);
    client.get("/").assert_contains("id=\"new-form\"").assert_contains("로그아웃");
    client.get("/login").assert_status(303).assert_header("Location", "/");

    client.post_form("/logout", &[]).assert_status(303);
    assert!(!client.get("/").text().contains("id=\"new-form\""));
}

#[test]
fn the_sixth_try_at_once_has_to_wait() {
    let app = app();
    let mut client = TestClient::new(&app).with_header("X-Forwarded-For", "203.0.113.9");
    // The password is right each time: a try is counted before the password is looked at.
    for _ in 0..5 {
        client.post_form("/login", &[("password", PASSWORD)]).assert_status(303);
        client.post_form("/logout", &[]);
    }
    // A login that succeeded gave the tries back, so use them up with a client that never does.
    let mut other = TestClient::new(&app).with_header("X-Forwarded-For", "198.51.100.7");
    for _ in 0..5 {
        other.send(Request::new(Method::Post, "/login").with_form(&[("password", "")])).assert_status(401);
    }
    let refused = other.post_form("/login", &[("password", PASSWORD)]);
    refused.assert_status(429).assert_contains("로그인 시도가 너무 잦습니다");
    assert!(refused.header("Retry-After").unwrap().parse::<u64>().unwrap() >= 1);
    client.post_form("/login", &[("password", PASSWORD)]).assert_status(303);
}

#[test]
fn an_entry_is_written_changed_and_deleted() {
    let app = app();
    let mut client = logged_in(&app);

    let created = client.post_form("/entries", &[("title", "  Rust의 소유권  "), ("body", "* Copy trait\n* https://example.com/a\n\n")]);
    created.assert_status(200).assert_header("Content-Type", "text/html; charset=utf-8");
    created
        .assert_contains("<article class=\"entry\" id=\"entry-1\">")
        .assert_contains("<h2 class=\"title\">Rust의 소유권</h2>")
        .assert_contains("<li>Copy trait</li>")
        .assert_contains("href=\"https://example.com/a\"")
        .assert_contains("hx-get=\"/entries/1/edit\"")
        .assert_contains("id=\"new-form\" hx-swap-oob=\"true\"");
    assert!(!created.text().contains("수정됨"));

    let form = client.get("/entries/1/edit");
    form.assert_status(200).assert_contains("hx-put=\"/entries/1\"").assert_contains("value=\"Rust의 소유권\"").assert_contains(">* Copy trait\n* https://example.com/a</textarea>");

    let updated = client.send(Request::new(Method::Put, "/entries/1").with_form(&[("title", "<b>제목</b>"), ("body", "본문 `code` <script>alert(1)</script>")]));
    updated.assert_status(200).assert_contains("&lt;b&gt;제목&lt;/b&gt;").assert_contains("<code>code</code>");
    assert!(!updated.text().contains("<script>"));

    // Anyone reads the fragment, without the buttons.
    let mut reader = TestClient::new(&app);
    let fragment = reader.get("/entries/1");
    fragment.assert_status(200).assert_contains("id=\"entry-1\"");
    assert!(!fragment.text().contains("hx-delete"));
    reader.get("/").assert_contains("id=\"entry-1\"");

    let deleted = client.delete("/entries/1");
    deleted.assert_status(200);
    assert_eq!(deleted.text(), "");
    client.delete("/entries/1").assert_status(404).assert_contains("항목을 찾을 수 없습니다");
    client.get("/entries/1").assert_status(404);
}

#[test]
fn what_the_client_got_wrong_is_a_4xx() {
    let app = app();
    let mut client = logged_in(&app);
    client.post_form("/entries", &[("title", "   "), ("body", " \n\t ")]).assert_status(400).assert_contains("제목이나 내용 중 하나는 있어야 합니다");
    let long = "가".repeat(100_000);
    client.post_form("/entries", &[("title", "x"), ("body", &long)]).assert_status(413).assert_contains("내용이 너무 깁니다");
    client.post_form("/preview", &[("body", &long)]).assert_status(413);
    client.get("/entries/abc").assert_status(400).assert_contains("잘못된 id 입니다");
    client.get("/entries/99999999999999999999").assert_status(400);
    client.get("/entries/7").assert_status(404);
    client.send(Request::new(Method::Put, "/entries/7").with_form(&[("title", "x")])).assert_status(404);
    client.get("/nowhere").assert_status(404);
    let wrong_method = client.send(Request::new(Method::Put, "/login"));
    wrong_method.assert_status(405);
    assert!(wrong_method.header("Allow").is_some());
}

#[test]
fn a_preview_is_the_markdown_rendered() {
    let app = app();
    let mut client = logged_in(&app);
    let preview = client.post_form("/preview", &[("body", "**굵게** <img src=x onerror=alert(1)>")]);
    preview.assert_status(200).assert_header("Cache-Control", "no-store").assert_contains("<strong>굵게</strong>");
    assert!(!preview.text().contains("onerror"));
    let empty = client.post_form("/preview", &[("body", "  \n ")]);
    empty.assert_status(200);
    assert_eq!(empty.text(), "");
}

#[test]
fn times_are_shown_in_the_zone() {
    let store = store();
    store.create("old", "body", "2026-08-22T03:34:57.168873093Z").unwrap();
    store.update(1, "old", "body", "2026-08-22T21:56:30.511299994Z").unwrap();
    let log = kera_log::Logger::builder().build();
    let app = routes::build(Context { store, auth: auth_with(""), zone: clock::zone("Asia/Seoul").unwrap(), files: StaticFiles::new(til_static::files()), log });
    let mut client = TestClient::new(&app);
    client.get("/").assert_contains("<time>2026-08-22 12:34</time>").assert_contains("<span class=\"edited\">2026-08-23 06:56 수정됨</span>");
}

// --- static files and compression ---

#[test]
fn static_files_have_their_types() {
    let app = app();
    let mut client = TestClient::new(&app);
    client.get("/static/style.css").assert_status(200).assert_header("Content-Type", "text/css; charset=utf-8");
    client.get("/static/htmx.min.js").assert_status(200).assert_header("Content-Type", "text/javascript; charset=utf-8");
    client.get("/static/icon-192.png").assert_status(200).assert_header("Content-Type", "image/png");
    client.get("/static/manifest.webmanifest").assert_status(200).assert_header("Content-Type", "application/manifest+json");
    client.get("/sw.js").assert_status(200).assert_header("Content-Type", "text/javascript; charset=utf-8").assert_header("Cache-Control", "no-cache").assert_contains("til-v1");
    client.get("/static/nothing.css").assert_status(404);
    client.get("/static/../src/main.rs").assert_status(404);
    client.get("/healthz").assert_status(200);
    assert_eq!(client.get("/health").text(), "ok");
}

fn gzip_request(target: &str) -> Request {
    Request::new(Method::Get, target).with_header("Accept-Encoding", "gzip, deflate, br")
}

#[test]
fn a_large_text_response_is_compressed() {
    let app = app();
    let mut client = TestClient::new(&app);
    let plain = client.get("/static/style.css");
    plain.assert_header("Vary", "Accept-Encoding");
    assert!(plain.header("Content-Encoding").is_none());

    let packed = client.send(gzip_request("/static/style.css"));
    packed.assert_status(200).assert_header("Content-Encoding", "gzip").assert_header("Content-Type", "text/css; charset=utf-8");
    let body = packed.response().body();
    assert!(body.len() < plain.response().body().len() / 2);
    assert_eq!(&body[..3], &[0x1f, 0x8b, 8]);

    // The page is over 512 bytes too, and varies by cookie as well.
    let page = client.send(gzip_request("/"));
    page.assert_header("Content-Encoding", "gzip");
    let varies: Vec<&str> = page.response().headers().iter().filter(|(name, _)| name.eq_ignore_ascii_case("Vary")).map(|(_, value)| value.as_str()).collect();
    assert!(varies.contains(&"Cookie") && varies.contains(&"Accept-Encoding"), "{:?}", varies);
}

#[test]
fn small_and_packed_responses_are_left_alone() {
    let app = app();
    let mut client = TestClient::new(&app);
    assert!(client.send(gzip_request("/health")).header("Content-Encoding").is_none());
    assert!(client.send(Request::new(Method::Get, "/static/style.css").with_header("Accept-Encoding", "br, gzip;q=0")).header("Content-Encoding").is_none());
    client.send(gzip_request("/nowhere")).assert_status(404);
}

// --- times ---

// The rows that the Go version wrote are read as they are, and new ones are written the same way.
#[test]
fn times_are_stored_as_go_wrote_them() {
    let instant = clock::parse("2026-08-22T03:34:57.168873093Z").unwrap();
    assert_eq!(instant.to_rfc3339(kera_time::Fraction::Trimmed), "2026-08-22T03:34:57.168873093Z");
    assert_eq!(clock::parse("2026-08-22T03:34:57Z").unwrap().to_rfc3339(kera_time::Fraction::Trimmed), "2026-08-22T03:34:57Z");
    assert_eq!(clock::parse("2026-08-22 03:34:57"), clock::parse("2026-08-22T03:34:57Z"));
    assert_eq!(clock::parse("2026-08-22T12:34:57+09:00"), clock::parse("2026-08-22T03:34:57Z"));
    assert!(clock::parse("yesterday").is_none());
    assert!(clock::parse(&clock::now_stored()).is_some());
}

#[test]
fn a_time_is_shown_to_the_minute_in_a_zone() {
    let instant = clock::parse("2026-08-22T15:34:57Z").unwrap();
    assert_eq!(clock::minute_of(&instant, clock::zone("Asia/Seoul").unwrap()), "2026-08-23 00:34");
    assert_eq!(clock::minute_of(&instant, clock::zone("UTC").unwrap()), "2026-08-22 15:34");
    assert_eq!(clock::minute_of(&instant, clock::zone("-05:30").unwrap()), "2026-08-22 10:04");
    assert_eq!(clock::zone("KST"), clock::zone("+09:00"));
    assert!(clock::zone("America/New_York").is_err());
}

#[test]
fn an_entry_is_edited_after_a_second() {
    let written = clock::parse("2026-08-22T03:34:57.5Z").unwrap();
    assert!(!clock::is_well_after(&clock::parse("2026-08-22T03:34:58.5Z").unwrap(), &written));
    assert!(clock::is_well_after(&clock::parse("2026-08-22T03:34:58.6Z").unwrap(), &written));
}
