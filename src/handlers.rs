//! HTTP handlers: SPA pages, file serving, directory listing, login.

use std::path::PathBuf;

use axum::{
    extract::{Path, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{Html, IntoResponse, Json, Response},
};
use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};
use serde::Serialize;
use tokio::fs;
use tokio_util::io::ReaderStream;

use crate::{
    auth,
    fsutil::{self, ensure_within, is_public, percent_decode, safe_join, split_segments},
    state::AppState,
};

// ---------------------------------------------------------------------------
// Security headers applied to every response
// ---------------------------------------------------------------------------

pub fn security_headers(mut response: Response) -> Response {
    let headers = response.headers_mut();
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    // Only set the app CSP if the handler didn't set a stricter one (e.g.
    // `sandbox` on user-served HTML/SVG files). insert() would clobber it.
    if !headers.contains_key(header::CONTENT_SECURITY_POLICY) {
        headers.insert(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static(
                "default-src 'self'; script-src 'self'; style-src 'self'; img-src 'self' data:; \
                 connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'",
            ),
        );
    }
    headers.insert(
        "permissions-policy",
        HeaderValue::from_static("camera=(), microphone=(), geolocation=()"),
    );
    response
}

// ---------------------------------------------------------------------------
// Auth helpers
// ---------------------------------------------------------------------------

fn token_from_cookies(jar: &CookieJar) -> Option<String> {
    jar.get("token").map(|c| c.value().to_string())
}

fn authed(state: &AppState, jar: &CookieJar) -> bool {
    token_from_cookies(jar).is_some_and(|t| auth::verify(&state.cfg, &t))
}

fn html(body: String) -> Response {
    Html(body).into_response()
}

// ---------------------------------------------------------------------------
// Static SPA pages (served from ./dist)
// ---------------------------------------------------------------------------

async fn read_dist(rel: &str) -> Option<String> {
    let path = PathBuf::from("./dist").join(rel);
    match fs::read_to_string(path).await {
        Ok(s) => Some(s),
        Err(_) => None,
    }
}

pub async fn page_login() -> Response {
    match read_dist("login/index.html").await {
        Some(body) => html(body),
        None => (StatusCode::INTERNAL_SERVER_ERROR, "login page missing").into_response(),
    }
}

pub async fn page_folder() -> Response {
    match read_dist("folder/index.html").await {
        Some(body) => html(body),
        None => (StatusCode::INTERNAL_SERVER_ERROR, "folder page missing").into_response(),
    }
}

pub async fn page_404() -> Response {
    match read_dist("404/index.html").await {
        Some(body) => (StatusCode::NOT_FOUND, Html(body)).into_response(),
        None => (StatusCode::NOT_FOUND, "404 Not Found").into_response(),
    }
}

// ---------------------------------------------------------------------------
// Login
// ---------------------------------------------------------------------------

pub async fn login(
    State(state): State<AppState>,
    jar: CookieJar,
    headers: HeaderMap,
    body: String,
) -> Response {
    // Already logged in? Send the user home with a plain 200 (the frontend
    // reads the body and navigates itself; a 303 here would be treated as a
    // download by some browsers when called via fetch()).
    if authed(&state, &jar) {
        return (StatusCode::OK, "ok").into_response();
    }

    // Rate limit by client IP.
    let ip = headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.split(',').next()?.trim().parse().ok())
        .or_else(|| {
            headers
                .get("x-real-ip")
                .and_then(|v| v.to_str().ok())
                .and_then(|s| s.parse().ok())
        })
        .unwrap_or(std::net::IpAddr::from([0, 0, 0, 0]));
    if !state.login_limiter.check(ip) {
        return (StatusCode::TOO_MANY_REQUESTS, "no").into_response();
    }

    // Body is a raw key (max 17 chars, enforced server-side).
    let key = body.trim();
    if !auth::key_exists(&state.cfg, key) {
        return (StatusCode::BAD_REQUEST, "no").into_response();
    }

    let Ok(token) = auth::sign(&state.cfg) else {
        return (StatusCode::INTERNAL_SERVER_ERROR, "no").into_response();
    };

    let mut cookie = Cookie::build(("token", token))
        .path("/")
        .http_only(true)
        .same_site(SameSite::Lax)
        .max_age(time::Duration::days(7));
    if let Some(domain) = &state.cfg.cookie_domain {
        cookie = cookie.domain(domain.clone());
    }
    if state.cfg.cookie_secure {
        cookie = cookie.secure(true);
    }
    let jar = jar.add(cookie);
    (StatusCode::OK, jar, "ok").into_response()
}

pub async fn logout(jar: CookieJar) -> Response {
    let jar = jar.remove(Cookie::from("token"));
    // 200 + JSON body: the frontend does fetch() then navigates itself.
    // Browsers treat any 3xx here as a "download" of the redirect target
    // when the request comes from fetch(), so we avoid it entirely.
    (StatusCode::OK, jar, "ok").into_response()
}

// ---------------------------------------------------------------------------
// Directory listing JSON (/_payload/...)
// ---------------------------------------------------------------------------

#[derive(Serialize)]
pub struct Entry {
    pub name: String,
    /// Path relative to the data root, '/' separators. Never absolute.
    pub path: String,
    pub is_file: bool,
    pub size: u64,
    /// Unix timestamp (seconds) of last modification, 0 if unknown.
    pub modified: i64,
}

#[derive(Serialize)]
pub struct Payload {
    /// Path relative to the data root, always starting with '/'.
    pub path: String,
    pub files: Vec<Entry>,
}

/// `GET /_payload` with no path lists the data root.
pub async fn payload_root(State(state): State<AppState>, jar: CookieJar) -> Response {
    payload(State(state), jar, Path(String::new())).await
}

pub async fn payload(
    State(state): State<AppState>,
    jar: CookieJar,
    Path(raw): Path<String>,
) -> Response {
    let raw = percent_decode(&raw);
    let segments = split_segments(&raw);

    let public = is_public(&segments);
    if !public && !authed(&state, &jar) {
        return (StatusCode::UNAUTHORIZED, "Unauthorized").into_response();
    }
    if fsutil::contains_hidden(&segments) {
        return (StatusCode::NOT_FOUND, "Not Found").into_response();
    }

    // Empty path means the data root itself.
    let joined = if segments.is_empty() {
        state.cfg.data_dir.clone()
    } else {
        let Ok(joined) = safe_join(&state.cfg.data_dir, &segments) else {
            return (StatusCode::BAD_REQUEST, "invalid path").into_response();
        };
        joined
    };
    let Ok(canonical) = ensure_within(&state.cfg.data_dir, &joined) else {
        return (StatusCode::NOT_FOUND, "Not Found").into_response();
    };

    let mut rd = match fs::read_dir(&canonical).await {
        Ok(rd) => rd,
        Err(_) => return (StatusCode::NOT_FOUND, "Not Found").into_response(),
    };

    let mut files: Vec<Entry> = Vec::new();
    while let Ok(Some(entry)) = rd.next_entry().await {
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        if name.starts_with('.') {
            continue;
        }
        let file_type = entry.file_type().await.ok();
        let is_file = file_type.as_ref().map(|t| t.is_file()).unwrap_or(false);
        // Never follow symlinks when listing: skip them entirely so a
        // symlink planted in the data dir cannot point outside the root.
        if file_type.as_ref().map(|t| t.is_symlink()).unwrap_or(false) {
            continue;
        }
        let (size, modified) = match entry.metadata().await {
            Ok(m) => (
                m.len(),
                m.modified()
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_secs() as i64)
                    .unwrap_or(0),
            ),
            Err(_) => (0, 0),
        };
        // Relative path from the data root with '/' separators, always
        // prefixed with a single '/' so the client can use it directly as a URL.
        let rel = if segments.is_empty() {
            format!("/{name}")
        } else {
            format!("/{}/{name}", segments.join("/"))
        };
        files.push(Entry {
            name: name.to_string(),
            path: rel,
            is_file,
            size,
            modified,
        });
    }
    // Folders first, then files; alphabetical within each group.
    files.sort_by(|a, b| b.is_file.cmp(&a.is_file).then_with(|| a.name.cmp(&b.name)));

    Json(Payload {
        path: format!("/{}", segments.join("/")),
        files,
    })
    .into_response()
}

// ---------------------------------------------------------------------------
// File / directory serving for any other path
// ---------------------------------------------------------------------------

pub async fn serve_path(
    State(state): State<AppState>,
    jar: CookieJar,
    uri: axum::http::Uri,
) -> Response {
    // Percent-decode the path first so names with spaces or special chars
    // (e.g. "my dir/a b&c.txt") resolve correctly.
    let raw_decoded = percent_decode(uri.path());
    let raw = raw_decoded.trim_start_matches('/');
    let segments = split_segments(&raw);
    let public = is_public(&segments);

    if !public && !authed(&state, &jar) {
        // Unauthenticated users get the login page (HTML), not a file.
        return page_login().await;
    }
    if fsutil::contains_hidden(&segments) {
        return page_404().await;
    }

    // Empty path means the data root itself.
    let joined = if segments.is_empty() {
        state.cfg.data_dir.clone()
    } else {
        let Ok(joined) = safe_join(&state.cfg.data_dir, &segments) else {
            return page_404().await;
        };
        joined
    };
    let Ok(canonical) = ensure_within(&state.cfg.data_dir, &joined) else {
        return page_404().await;
    };

    let meta = match fs::metadata(&canonical).await {
        Ok(m) => m,
        Err(_) => return page_404().await,
    };

    if meta.is_dir() {
        return page_folder().await;
    }

    if !meta.is_file() {
        return page_404().await;
    }

    // Stream the file with a guessed content type.
    let mime = mime_guess::from_path(&canonical)
        .first_or_octet_stream()
        .to_string();
    let kind = classify(&canonical);

    let file = match fs::File::open(&canonical).await {
        Ok(f) => f,
        Err(_) => return page_404().await,
    };
    let stream = ReaderStream::new(file);
    let body = axum::body::Body::from_stream(stream);

    let mut builder = Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, mime)
        .header(header::CONTENT_DISPOSITION, kind.disposition());

    // HTML and SVG can carry scripts. Serve them inline but sandboxed:
    // `CSP: sandbox allow-scripts` runs their scripts in an OPAQUE origin —
    // no cookie access (plus the cookie is HttpOnly), no API reads (CORS),
    // and, crucially, no `allow-same-origin`, so the file can never strip
    // the sandbox and execute in the app's real origin. Never add
    // `allow-same-origin` here: that combo lets the document escape the
    // sandbox entirely.
    if kind == ServeKind::SandboxedHtml {
        builder = builder.header(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static("sandbox allow-scripts"),
        );
    }

    builder
        .body(body)
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

enum ServeKind {
    /// Render in the browser as-is (text, images except SVG, media, PDF).
    Inline,
    /// HTML/SVG: render inline but under `CSP: sandbox` (no scripts, opaque origin).
    SandboxedHtml,
    /// Anything else (binaries, archives, unknown): force a download.
    Download,
}

impl ServeKind {
    fn disposition(&self) -> &'static str {
        match self {
            Self::Inline | Self::SandboxedHtml => "inline",
            Self::Download => "attachment",
        }
    }
}

impl PartialEq for ServeKind {
    fn eq(&self, other: &Self) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other)
    }
}

fn classify(path: &std::path::Path) -> ServeKind {
    let Some(m) = mime_guess::from_path(path).first() else {
        return ServeKind::Download;
    };
    match (m.type_(), m.subtype()) {
        (mime::TEXT, mime::HTML) => ServeKind::SandboxedHtml,
        (mime::IMAGE, mime::SVG) => ServeKind::SandboxedHtml,
        (mime::TEXT, _) | (mime::IMAGE, _) | (mime::AUDIO, _) | (mime::VIDEO, _) => {
            ServeKind::Inline
        }
        (mime::APPLICATION, mime::PDF) => ServeKind::Inline,
        _ => ServeKind::Download,
    }
}
