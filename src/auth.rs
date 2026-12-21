//! The one password, and the session cookie that a login gives.
//!
//! The session is a signed cookie and nothing on the server: `EXPIRY.SIGNATURE`, where the signature is
//! HMAC-SHA-256 over the epoch, a zero byte and the expiry, in unpadded URL-safe base64. That is the cookie that
//! the Go version issued, so its sessions stay valid.

use std::time::Duration;

use kera_aead::equal_in_constant_time;
use kera_sha::{sha256, HmacSha256};
use keratine::{Cookie, Request, Response, Status};

use crate::clock::Instant;
use crate::ratelimit::LoginLimiter;

pub const SESSION_COOKIE: &str = "til_session";
const SESSION_SECONDS: i64 = 30 * 24 * 60 * 60;
/// A wrong password is answered this much later, to slow down whoever is guessing.
pub const LOGIN_FAIL_DELAY_MILLIS: u64 = 500;

pub struct Auth {
    password_hash: [u8; 32],
    secret: Vec<u8>,
    epoch: String,
    secure: bool,
    limiter: LoginLimiter,
}

/// What `Auth::new` reads from the environment, as values, so that a test builds one too.
pub struct AuthSettings {
    pub password: String,
    /// The signing key. Empty derives one from the password, which is unsafe: see `derives_its_key`.
    pub session_secret: String,
    /// Signed with each cookie, so raising it revokes every session at once.
    pub session_epoch: String,
    /// Whether cookies carry `Secure`, which they do everywhere but on http://localhost.
    pub secure_cookies: bool,
}

impl Auth {
    pub fn new(settings: &AuthSettings) -> Result<Auth, String> {
        if settings.password.is_empty() {
            return Err("TIL_PASSWORD 환경변수가 필요합니다".to_string());
        }
        let secret = if settings.session_secret.is_empty() {
            let mut seed = b"til-session\0".to_vec();
            seed.extend_from_slice(settings.password.as_bytes());
            sha256(&seed).to_vec()
        } else {
            settings.session_secret.as_bytes().to_vec()
        };
        Ok(Auth {
            password_hash: sha256(settings.password.as_bytes()),
            secret,
            epoch: if settings.session_epoch.is_empty() { "1".to_string() } else { settings.session_epoch.clone() },
            secure: settings.secure_cookies,
            limiter: LoginLimiter::new(),
        })
    }

    /// Compares hashes, in constant time, so that neither the password nor its length shows in the timing.
    pub fn check(&self, password: &str) -> bool {
        equal_in_constant_time(&sha256(password.as_bytes()), &self.password_hash)
    }

    /// Whether this client may try a password now; if not, how long until it may.
    pub fn allow_login(&self, req: &Request) -> Result<(), Duration> {
        self.limiter.take(&client_ip(req))
    }

    pub fn login_succeeded(&self, req: &Request) {
        self.limiter.reset(&client_ip(req));
    }

    fn sign(&self, message: &str) -> String {
        let mut mac = HmacSha256::new(&self.secret);
        mac.update(self.epoch.as_bytes());
        mac.update(&[0]);
        mac.update(message.as_bytes());
        base64_url(&mac.finish())
    }

    fn cookie(&self, value: &str, max_age: i64) -> Cookie {
        Cookie::new(SESSION_COOKIE, value).secure(self.secure).max_age(max_age)
    }

    /// `response` with a new session.
    pub fn issue(&self, response: Response) -> Response {
        let expiry = Instant::now().unix_seconds().saturating_add(SESSION_SECONDS).to_string();
        let value = format!("{}.{}", expiry, self.sign(&expiry));
        response.with_cookie(&self.cookie(&value, SESSION_SECONDS))
    }

    /// `response` telling the browser to drop its session. A cookie that leaked stays valid until `SESSION_EPOCH`
    /// changes.
    pub fn revoke(&self, response: Response) -> Response {
        response.with_cookie(&self.cookie("", 0))
    }

    pub fn logged_in(&self, req: &Request) -> bool {
        let cookie = match req.cookie(SESSION_COOKIE) {
            Some(cookie) => cookie,
            None => return false,
        };
        let (expiry, signature) = match cookie.split_once('.') {
            Some(parts) => parts,
            None => return false,
        };
        if !equal_in_constant_time(signature.as_bytes(), self.sign(expiry).as_bytes()) {
            return false;
        }
        match expiry.parse::<i64>() {
            Ok(expiry) => Instant::now().unix_seconds() < expiry,
            Err(_) => false,
        }
    }

    /// What to answer in place of a handler that needs a session, if the request has none.
    pub fn refusal(&self, req: &Request) -> Option<Response> {
        if self.logged_in(req) {
            return None;
        }
        let refused = if req.header("HX-Request") == Some("true") {
            // htmx follows HX-Redirect itself; a 303 would be swapped into the page.
            Response::empty(Status::UNAUTHORIZED).with_header("HX-Redirect", "/login")
        } else {
            Response::redirect_with("/login", Status::SEE_OTHER)
        };
        Some(no_store(refused))
    }
}

/// Keeps a shared cache from storing a response that depends on who asks.
pub fn no_store(response: Response) -> Response {
    response.with_header("Cache-Control", "no-store").add_header("Vary", "Cookie")
}

/// The address that the rate limit counts by.
///
/// Cloud Run's front end appends the address it saw to `X-Forwarded-For`, after whatever the client sent, so the
/// last entry is real and the ones before it are not to be trusted.
pub fn client_ip(req: &Request) -> String {
    if let Some(forwarded) = req.header("X-Forwarded-For") {
        let last = forwarded.rsplit(',').next().unwrap_or("").trim();
        if !last.is_empty() {
            return last.to_string();
        }
    }
    let peer = req.remote_addr().unwrap_or("");
    match peer.rsplit_once(':') {
        Some((host, _port)) => host.to_string(),
        None => peer.to_string(),
    }
}

const URL_ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// Base64 in the URL-safe alphabet without padding, as Go's `base64.RawURLEncoding`.
pub fn base64_url(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() / 3 * 4 + 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk.first().copied().unwrap_or(0) as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let word = (b0 << 16) | (b1 << 8) | b2;
        let symbols = [word >> 18, word >> 12, word >> 6, word];
        for symbol in symbols.iter().take(chunk.len() + 1) {
            out.push(URL_ALPHABET.get((symbol & 63) as usize).copied().unwrap_or(b'A') as char);
        }
    }
    out
}
