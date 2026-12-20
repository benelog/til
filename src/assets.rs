//! The files of `static/`, which the build writes into the program (`til_assets`), served from memory.

use keratine::{Request, Response};

use crate::compress;

struct Asset {
    path: &'static str,
    content_type: &'static str,
    bytes: &'static [u8],
    /// The same bytes as gzip, made once at startup, for the files that shrink.
    packed: Option<Vec<u8>>,
}

/// Go's table has no `.webmanifest`, and a manifest sent as text/plain is not one.
fn content_type_of(path: &str) -> &'static str {
    match path.rsplit_once('.').map(|(_, extension)| extension) {
        Some("css") => "text/css; charset=utf-8",
        Some("js") => "text/javascript; charset=utf-8",
        Some("html") => "text/html; charset=utf-8",
        Some("png") => "image/png",
        Some("svg") => "image/svg+xml",
        Some("webmanifest") => "application/manifest+json",
        Some("json") => "application/json",
        Some("txt") => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

pub struct Assets {
    assets: Vec<Asset>,
}

impl Assets {
    pub fn load() -> Assets {
        let mut assets = Vec::new();
        for path in til_assets::paths() {
            if let Some(bytes) = til_assets::find(path) {
                let content_type = content_type_of(path);
                let packed = if bytes.len() >= compress::MIN_SIZE && compress::compressible(content_type) { Some(til_gzip::gzip(bytes)) } else { None };
                assets.push(Asset { path, content_type, bytes, packed });
            }
        }
        Assets { assets }
    }

    /// The response for the file at `path`, which is relative to `static/`; `None` if there is no such file.
    pub fn serve(&self, path: &str, req: &Request) -> Option<Response> {
        let asset = self.assets.iter().find(|asset| asset.path == path)?;
        Some(match &asset.packed {
            Some(packed) if compress::accepts_gzip(req) => Response::bytes(asset.content_type, packed.clone()).with_header("Content-Encoding", "gzip"),
            _ => Response::bytes(asset.content_type, asset.bytes.to_vec()),
        })
    }
}
