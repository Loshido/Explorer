//! Filesystem safety helpers.
//!
//! Every user-supplied path goes through `resolve`, which rejects anything
//! that would escape the data directory (traversal via `..`, absolute
//! paths, etc.) by canonicalizing and re-checking the prefix.

use std::{
    io,
    path::{Component, Path, PathBuf},
};

/// Sanitize a raw URL path segment list into a safe path relative to `root`.
/// Returns `Err` on any traversal attempt or invalid segment.
pub fn safe_join(root: &Path, segments: &[&str]) -> io::Result<PathBuf> {
    let mut out = root.to_path_buf();
    for seg in segments {
        if seg.is_empty() || *seg == "." || *seg == ".." || seg.contains(['/', '\\', '\0']) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "invalid path segment",
            ));
        }
        out.push(seg);
    }
    Ok(out)
}

/// Canonicalize `path` and verify it is still inside `root`.
/// This is the authoritative containment check used before serving a file.
///
/// Two layers:
/// 1. Every component of `path` *below* `root` is checked with
///    `symlink_metadata`, so a symlink anywhere under the data dir is rejected
///    before it is ever followed (the root prefix itself is trusted — it is
///    admin-configured and may legitimately contain symlinks, e.g. `/tmp`).
/// 2. The fully canonicalized path must still be within the canonicalized
///    root, which defeats any remaining escape (`..`, absolute targets).
pub fn ensure_within(root: &Path, path: &Path) -> io::Result<PathBuf> {
    let canonical_root = root
        .canonicalize()
        .map_err(|e| io::Error::new(e.kind(), format!("data dir unavailable: {e}")))?;

    if let Ok(rel) = path.strip_prefix(root) {
        let mut acc = root.to_path_buf();
        for comp in rel.components() {
            if let Component::Normal(s) = comp {
                acc.push(s);
                if std::fs::symlink_metadata(&acc)
                    .map(|m| m.file_type().is_symlink())
                    .unwrap_or(false)
                {
                    return Err(io::Error::new(
                        io::ErrorKind::PermissionDenied,
                        "symlink in path",
                    ));
                }
            }
        }
    }

    let canonical = path.canonicalize()?;
    if canonical == canonical_root || canonical.starts_with(&canonical_root) {
        Ok(canonical)
    } else {
        Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "path escapes data directory",
        ))
    }
}

/// True if `path` (relative, already joined) is under the public prefix.
pub fn is_public(segments: &[&str]) -> bool {
    segments.first() == Some(&"public")
}

/// Reject paths containing any component starting with '.' (hidden files),
/// applied per segment so `a/.hidden/b` is also blocked.
pub fn contains_hidden(segments: &[&str]) -> bool {
    segments.iter().any(|s| s.starts_with('.'))
}

/// Split a raw URL path into clean segments, rejecting `.`/`..` and empty
/// duplicates but keeping the relative shape for joining.
pub fn split_segments(raw: &str) -> Vec<&str> {
    raw.split('/')
        .filter(|s| !s.is_empty() && *s != "." && *s != "..")
        .collect()
}

/// Percent-decode a URL path (`%20` -> space, `%26` -> `&`, ...).
/// Invalid sequences are left as-is. `+` is NOT decoded to space in paths.
pub fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = |b: u8| -> Option<u8> {
                match b {
                    b'0'..=b'9' => Some(b - b'0'),
                    b'a'..=b'f' => Some(b - b'a' + 10),
                    b'A'..=b'F' => Some(b - b'A' + 10),
                    _ => None,
                }
            };
            if let (Some(h), Some(l)) = (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                out.push(h * 16 + l);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    // Lossy: non-UTF8 byte sequences become U+FFFD; that simply won't match
    // any real file name, which fails safe (404).
    String::from_utf8_lossy(&out).into_owned()
}
