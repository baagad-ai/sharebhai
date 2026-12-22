//! The embedded web files: content type, cache rules, validators and gzip.
//!
//! Compressible files are gzipped once, the first time a client that accepts
//! gzip asks, and the result is kept for the life of the process. Every
//! response carries an ETag so a repeat visit costs a 304, not the bytes.

use std::borrow::Cow;
use std::collections::HashMap;
use std::io::Write;
use std::sync::{LazyLock, Mutex};

use axum::body::{Body, Bytes};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use flate2::Compression;
use flate2::write::GzEncoder;

#[derive(rust_embed::RustEmbed)]
#[folder = "web/dist"]
struct Dist;

struct Packed {
    hash: String,
    gzip: Option<Bytes>,
}

static PACKED: LazyLock<Mutex<HashMap<String, Packed>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

pub fn content_type(path: &str) -> &'static str {
    match path.rsplit('.').next().unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "json" | "map" => "application/json",
        "webmanifest" => "application/manifest+json",
        "svg" => "image/svg+xml",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        "glb" => "model/gltf-binary",
        "png" => "image/png",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        _ => "application/octet-stream",
    }
}

fn compressible(path: &str) -> bool {
    matches!(
        path.rsplit('.').next().unwrap_or(""),
        "html" | "css" | "js" | "mjs" | "json" | "map" | "webmanifest" | "svg" | "glb" | "ico"
    )
}

fn cache_control(path: &str) -> &'static str {
    if path.ends_with(".html") || path == "sw.js" || path.ends_with(".webmanifest") {
        "no-cache"
    } else if path.starts_with("assets/") {
        "public, max-age=31536000, immutable"
    } else {
        "public, max-age=3600"
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn accepts_gzip(headers: &HeaderMap) -> bool {
    headers
        .get_all(header::ACCEPT_ENCODING)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(','))
        .any(|part| {
            let mut it = part.split(';');
            let name = it.next().unwrap_or("").trim();
            let refused = it.any(|p| {
                p.trim()
                    .strip_prefix("q=")
                    .and_then(|q| q.trim().parse::<f32>().ok())
                    .is_some_and(|q| q <= 0.0)
            });
            !refused && (name.eq_ignore_ascii_case("gzip") || name.eq_ignore_ascii_case("x-gzip"))
        })
}

pub fn etag_matches(headers: &HeaderMap, etag: &str) -> bool {
    headers
        .get_all(header::IF_NONE_MATCH)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(','))
        .map(str::trim)
        .any(|t| t == "*" || t.strip_prefix("W/").unwrap_or(t) == etag)
}

fn gzip_bytes(data: &[u8]) -> Option<Bytes> {
    let mut enc = GzEncoder::new(Vec::with_capacity(data.len() / 3), Compression::best());
    enc.write_all(data).ok()?;
    let out = enc.finish().ok()?;
    (out.len() < data.len()).then(|| Bytes::from(out))
}

fn packed(path: &str, hash: &str, data: &[u8]) -> Option<Bytes> {
    {
        let map = PACKED.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(p) = map.get(path)
            && p.hash == hash
        {
            return p.gzip.clone();
        }
    }
    let gzip = gzip_bytes(data);
    PACKED.lock().unwrap_or_else(|e| e.into_inner()).insert(
        path.to_string(),
        Packed {
            hash: hash.to_string(),
            gzip: gzip.clone(),
        },
    );
    gzip
}

pub fn warm() {
    for path in Dist::iter() {
        if compressible(&path)
            && let Some(file) = Dist::get(&path)
        {
            packed(&path, &hex(&file.metadata.sha256_hash()[..16]), &file.data);
        }
    }
}

fn header_value(v: &str) -> HeaderValue {
    HeaderValue::from_str(v).unwrap_or_else(|_| HeaderValue::from_static(""))
}

pub fn serve(path: &str, request: &HeaderMap) -> Response {
    let Some(file) = Dist::get(path) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let hash = hex(&file.metadata.sha256_hash()[..16]);
    let squeezable = compressible(path);
    let gzip = if squeezable && accepts_gzip(request) {
        packed(path, &hash, &file.data)
    } else {
        None
    };
    let etag = if gzip.is_some() {
        format!("\"{hash}-gz\"")
    } else {
        format!("\"{hash}\"")
    };
    let mut res = Response::new(Body::empty());
    let h = res.headers_mut();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static(content_type(path)),
    );
    h.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static(cache_control(path)),
    );
    h.insert(header::ETAG, header_value(&etag));
    if squeezable {
        h.insert(header::VARY, HeaderValue::from_static("Accept-Encoding"));
    }
    if gzip.is_some() {
        h.insert(header::CONTENT_ENCODING, HeaderValue::from_static("gzip"));
    }
    if etag_matches(request, &etag) {
        *res.status_mut() = StatusCode::NOT_MODIFIED;
        return res;
    }
    let body = match gzip {
        Some(b) => b,
        None => match file.data {
            Cow::Borrowed(b) => Bytes::from_static(b),
            Cow::Owned(v) => Bytes::from(v),
        },
    };
    *res.body_mut() = Body::from(body);
    res
}
