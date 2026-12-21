//! Every route and filter of the app, as plain closures over the store and the login.

use std::sync::Arc;

use kera_log::{warn, Logger};
use kera_template::Html;
use keratine::{App, HttpError, Request, Response, Status};
use keratine_static::StaticFiles;

use crate::auth::{client_ip, no_store, Auth, LOGIN_FAIL_DELAY_MILLIS};
use crate::clock::{self, Zone};
use crate::store::Store;
use crate::templates;
use crate::views::{markdown, EntryView};

/// What the handlers share.
pub struct Context {
    pub store: Store,
    pub auth: Auth,
    pub zone: Zone,
    /// `static/`, built into the program.
    pub files: StaticFiles,
    pub log: Logger,
}

/// A page or a fragment. Each depends on who asks, so none may be kept by a shared cache.
fn html(markup: Html) -> Response {
    no_store(Response::html(markup))
}

fn page(logged_in: bool, content: Html) -> Response {
    html(templates::page(logged_in, content))
}

fn login_page(status: Status, error: &str) -> Response {
    page(false, templates::login(error)).with_status(status)
}

/// The id in the path. One that is not a number is the client's mistake.
fn entry_id(req: &Request) -> Result<i64, HttpError> {
    req.path_param("id")?.parse::<i64>().map_err(|_| HttpError::bad_request("잘못된 id 입니다"))
}

fn no_entry() -> HttpError {
    HttpError::not_found("항목을 찾을 수 없습니다")
}

/// The longest Markdown that is taken. The renderer's memory grows with its input, by up to a few hundred bytes for
/// each byte of a text built to be costly, so the text has a bound well under the server's limit for a body.
const MAX_MARKDOWN_BYTES: usize = 256 * 1024;

fn markdown_field(req: &Request) -> Result<String, HttpError> {
    let body = req.form_param("body").unwrap_or_default();
    if body.len() > MAX_MARKDOWN_BYTES {
        return Err(HttpError::new(Status::PAYLOAD_TOO_LARGE, "내용이 너무 깁니다 (256KB 까지)"));
    }
    Ok(body)
}

/// The title and the body of a form, trimmed; one of them has to say something.
fn entry_form(req: &Request) -> Result<(String, String), HttpError> {
    let title = req.form_param("title").unwrap_or_default().trim().to_string();
    let body = markdown_field(req)?.trim_end_matches([' ', '\t', '\r', '\n']).to_string();
    if title.is_empty() && body.trim().is_empty() {
        return Err(HttpError::bad_request("제목이나 내용 중 하나는 있어야 합니다"));
    }
    Ok((title, body))
}

fn now() -> String {
    clock::now_stored()
}

fn index(ctx: &Context, req: &Request) -> Result<Response, HttpError> {
    let logged_in = ctx.auth.logged_in(req);
    let entries = ctx.store.list()?;
    let mut views = Vec::with_capacity(entries.len());
    for entry in &entries {
        views.push(EntryView::new(entry, logged_in, &ctx.zone));
    }
    Ok(page(logged_in, templates::index(logged_in, &views)))
}

fn login_form(ctx: &Context, req: &Request) -> Result<Response, HttpError> {
    if ctx.auth.logged_in(req) {
        return Ok(no_store(Response::redirect_with("/", Status::SEE_OTHER)));
    }
    Ok(login_page(Status::OK, ""))
}

fn login(ctx: &Context, req: &Request) -> Result<Response, HttpError> {
    // The try is counted before the password is looked at, right or wrong.
    if let Err(wait) = ctx.auth.allow_login(req) {
        warn!(ctx.log, "로그인 시도 과다: {} ({}초 대기)", client_ip(req), wait.as_secs());
        let retry_after = wait.as_secs().saturating_add(1).to_string();
        return Ok(login_page(Status::TOO_MANY_REQUESTS, "로그인 시도가 너무 잦습니다. 잠시 후 다시 시도해주세요.").with_header("Retry-After", &retry_after));
    }
    if !ctx.auth.check(&req.form_param("password").unwrap_or_default()) {
        std::thread::sleep(std::time::Duration::from_millis(LOGIN_FAIL_DELAY_MILLIS));
        return Ok(login_page(Status::UNAUTHORIZED, "비밀번호가 맞지 않습니다."));
    }
    ctx.auth.login_succeeded(req);
    Ok(ctx.auth.issue(no_store(Response::redirect_with("/", Status::SEE_OTHER))))
}

fn logout(ctx: &Context, _req: &Request) -> Result<Response, HttpError> {
    Ok(ctx.auth.revoke(no_store(Response::redirect_with("/", Status::SEE_OTHER))))
}

/// One entry as a fragment, which is what "cancel" in the edit form swaps back in.
fn entry(ctx: &Context, req: &Request) -> Result<Response, HttpError> {
    let found = ctx.store.get(entry_id(req)?)?.ok_or_else(no_entry)?;
    Ok(html(templates::entry(&EntryView::new(&found, ctx.auth.logged_in(req), &ctx.zone))))
}

fn edit_form(ctx: &Context, req: &Request) -> Result<Response, HttpError> {
    let found = ctx.store.get(entry_id(req)?)?.ok_or_else(no_entry)?;
    Ok(html(templates::entry_form(&EntryView::new(&found, true, &ctx.zone))))
}

/// The new entry, and with it an empty form that htmx swaps in out of band.
fn create(ctx: &Context, req: &Request) -> Result<Response, HttpError> {
    let (title, body) = entry_form(req)?;
    let created = ctx.store.create(&title, &body, &now())?;
    Ok(html(templates::created(&EntryView::new(&created, true, &ctx.zone))))
}

fn update(ctx: &Context, req: &Request) -> Result<Response, HttpError> {
    let id = entry_id(req)?;
    let (title, body) = entry_form(req)?;
    let updated = ctx.store.update(id, &title, &body, &now())?.ok_or_else(no_entry)?;
    Ok(html(templates::entry(&EntryView::new(&updated, true, &ctx.zone))))
}

/// An empty 200, which htmx swaps in place of the entry.
fn delete(ctx: &Context, req: &Request) -> Result<Response, HttpError> {
    if !ctx.store.delete(entry_id(req)?)? {
        return Err(no_entry());
    }
    Ok(no_store(Response::empty(Status::OK)))
}

fn preview(_ctx: &Context, req: &Request) -> Result<Response, HttpError> {
    let body = markdown_field(req)?;
    if body.trim().is_empty() {
        return Ok(html(Html::trusted(String::new())));
    }
    Ok(html(markdown(&body)))
}

/// An error as a line of text. A 5xx's message is for the log, which Keratine writes.
fn error_page(_req: &Request, error: &HttpError) -> Response {
    let status = error.status();
    let shown = if status.is_server_error() { "서버 오류가 발생했습니다" } else { error.message() };
    Response::text(format!("{}\n", shown)).with_status(status).with_header("X-Content-Type-Options", "nosniff")
}

/// A missing static file answers as Go's file server did, rather than with the path that `keratine_static` names.
fn not_found_as_go(error: HttpError) -> HttpError {
    if error.status() == Status::NOT_FOUND { HttpError::not_found("404 page not found") } else { error }
}

type Handler = fn(&Context, &Request) -> Result<Response, HttpError>;

/// `handler` over the shared context, for anyone.
fn open(ctx: &Arc<Context>, handler: Handler) -> impl Fn(&Request) -> Result<Response, HttpError> + Send + Sync + 'static {
    let ctx = ctx.clone();
    move |req: &Request| handler(&ctx, req)
}

/// `handler` over the shared context, for a request with a session; any other is sent to the login.
fn protected(ctx: &Arc<Context>, handler: Handler) -> impl Fn(&Request) -> Result<Response, HttpError> + Send + Sync + 'static {
    let ctx = ctx.clone();
    move |req: &Request| match ctx.auth.refusal(req) {
        Some(refused) => Ok(refused),
        None => handler(&ctx, req),
    }
}

pub fn build(context: Context) -> App {
    let ctx = Arc::new(context);
    let mut app = App::new();

    let files = ctx.clone();
    app.get("/static/*", move |req: &Request| files.files.serve(req).map_err(not_found_as_go));
    // A service worker controls only what is under its own path, so the file in static/ is served from the root.
    // It is revalidated each time: a worker that a cache holds on to never updates.
    let worker = ctx.clone();
    app.get("/sw.js", move |req: &Request| match worker.files.serve_path(req, "sw.js") {
        Ok(response) => Ok(response.with_header("Cache-Control", "no-cache")),
        Err(error) => Err(not_found_as_go(error)),
    });
    // Cloud Run's front end answers /healthz itself, with a 404, so the same check is at /health too.
    app.get("/healthz", |_: &Request| Ok(Response::text("ok")));
    app.get("/health", |_: &Request| Ok(Response::text("ok")));

    app.get("/", open(&ctx, index));
    app.get("/login", open(&ctx, login_form));
    app.post("/login", open(&ctx, login));
    app.post("/logout", open(&ctx, logout));

    app.get("/entries/{id}", open(&ctx, entry));
    app.get("/entries/{id}/edit", protected(&ctx, edit_form));
    app.post("/entries", protected(&ctx, create));
    app.put("/entries/{id}", protected(&ctx, update));
    app.delete("/entries/{id}", protected(&ctx, delete));
    app.post("/preview", protected(&ctx, preview));

    app.on_error(error_page);
    // Cloud Run's front end doesn't compress what a container answers, so the app does.
    app.after(keratine_gzip::filter);
    app
}
