//! gzip for the responses that gain from it.
//!
//! Cloud Run's front end doesn't compress what a container answers, so the app does. A response that already has a
//! `Content-Encoding` is left alone, and a proxy in front follows the same rule, so nothing is compressed twice.

use keratine::{Request, Response, Status};

/// A smaller body gains nothing, or grows.
pub const MIN_SIZE: usize = 512;

/// Whether a body of this type shrinks. Formats that are compressed already, such as PNG, are left out.
pub fn compressible(content_type: &str) -> bool {
    let media_type = content_type.split(';').next().unwrap_or("").trim().to_ascii_lowercase();
    media_type.starts_with("text/")
        || matches!(
            media_type.as_str(),
            "application/javascript" | "application/json" | "application/xml" | "application/manifest+json" | "application/xhtml+xml" | "image/svg+xml"
        )
}

/// Whether `Accept-Encoding` names gzip, and not as `gzip;q=0`.
pub fn accepts_gzip(req: &Request) -> bool {
    let accepted = match req.header("Accept-Encoding") {
        Some(accepted) => accepted,
        None => return false,
    };
    for coding in accepted.split(',') {
        let (name, params) = match coding.split_once(';') {
            Some((name, params)) => (name, params),
            None => (coding, ""),
        };
        if name.trim().eq_ignore_ascii_case("gzip") {
            let params = params.replace(' ', "");
            let refused = params == "q=0" || (params.starts_with("q=0.") && params.trim_start_matches("q=0.").chars().all(|c| c == '0'));
            return !refused;
        }
    }
    false
}

/// Whether `response` is one to compress: large enough, of a type that shrinks, with a body, and not encoded yet.
pub fn wants_gzip(response: &Response) -> bool {
    let status = response.status();
    response.header("Content-Encoding").is_none()
        && status != Status::NO_CONTENT
        && status != Status::NOT_MODIFIED
        && response.body().len() >= MIN_SIZE
        && compressible(response.header("Content-Type").unwrap_or(""))
}

/// The `after` filter: every response says that it varies by `Accept-Encoding`, since one URL is sent both ways, and
/// goes out compressed to a client that takes gzip.
pub fn apply(req: &Request, response: Response) -> Response {
    let response = response.add_header("Vary", "Accept-Encoding");
    if !accepts_gzip(req) || !wants_gzip(&response) {
        return response;
    }
    let packed = til_gzip::gzip(response.body());
    response.with_body(packed).with_header("Content-Encoding", "gzip")
}
