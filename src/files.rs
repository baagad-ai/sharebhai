//! Pure rules for files: names, types, ranges. No disk, no network, so each rule
//! can be tested alone.

use std::path::{Path, PathBuf};

const RESERVED: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];
const MAX_NAME_CHARS: usize = 150;

/// A file name that is safe to create in the receive folder, from whatever the
/// phone called it. Never contains a path, a stream (`:`), a control character,
/// a reserved device name or a trailing dot or space.
pub fn safe_name(raw: &str) -> String {
    // Only the last path part counts: "..\..\evil.exe" becomes "evil.exe".
    let last = raw.rsplit(['/', '\\']).next().unwrap_or("");
    let cleaned: String = last
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*'))
        .collect();
    let mut name = cleaned
        .trim_start_matches(' ')
        .trim_end_matches(['.', ' '])
        .to_string();
    if name.is_empty() {
        name = "file".into();
    }
    // Keep the extension when shortening.
    if name.chars().count() > MAX_NAME_CHARS {
        let (stem, ext) = split_ext(&name);
        let keep = MAX_NAME_CHARS.saturating_sub(ext.chars().count());
        name = format!("{}{ext}", stem.chars().take(keep).collect::<String>());
    }
    let base = name.split('.').next().unwrap_or("").to_ascii_uppercase();
    if RESERVED.contains(&base.as_str()) {
        name.insert(0, '_');
    }
    name
}

/// ("report", ".pdf"); a leading dot alone is not an extension.
fn split_ext(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], &name[i..]),
        _ => (name, ""),
    }
}

/// `name`, then `stem (1).ext`, `stem (2).ext`, ... : the n-th candidate.
pub fn candidate(name: &str, n: u32) -> String {
    if n == 0 {
        return name.to_string();
    }
    let (stem, ext) = split_ext(name);
    format!("{stem} ({n}){ext}")
}

/// Create an empty file with a name that did not exist, atomically (create-new),
/// and return its path and name. An existing file is never touched.
pub fn reserve_unique(dir: &Path, name: &str) -> std::io::Result<(PathBuf, String)> {
    for n in 0..10_000 {
        let candidate = candidate(name, n);
        let path = dir.join(&candidate);
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(_) => return Ok((path, candidate)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(std::io::Error::other("too many files with that name"))
}

fn ext_of(name: &str) -> String {
    split_ext(name)
        .1
        .trim_start_matches('.')
        .to_ascii_lowercase()
}

/// The type from the extension. The phone's claim is never trusted.
pub fn mime_for(name: &str) -> &'static str {
    match ext_of(name).as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" | "jfif" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "bmp" => "image/bmp",
        "heic" | "heif" => "image/heic",
        "svg" => "image/svg+xml",
        "mp4" | "m4v" => "video/mp4",
        "mov" => "video/quicktime",
        "webm" => "video/webm",
        "mkv" => "video/x-matroska",
        "avi" => "video/x-msvideo",
        "pdf" => "application/pdf",
        "txt" | "md" | "log" => "text/plain",
        "zip" => "application/zip",
        _ => "application/octet-stream",
    }
}

/// Types the Quick look may show in the page itself. Anything that can carry
/// script (html, svg, xml) is never inline: it would run in this app's origin.
pub fn inline_ok(mime: &str) -> bool {
    matches!(
        mime,
        "image/png"
            | "image/jpeg"
            | "image/gif"
            | "image/webp"
            | "image/avif"
            | "image/bmp"
            | "video/mp4"
            | "video/webm"
            | "video/quicktime"
            | "application/pdf"
    )
}

/// Types that run code when opened. "Open" shows these in their folder instead.
pub fn runs_code(name: &str) -> bool {
    matches!(
        ext_of(name).as_str(),
        "exe"
            | "com"
            | "scr"
            | "bat"
            | "cmd"
            | "msi"
            | "msp"
            | "ps1"
            | "psm1"
            | "vbs"
            | "vbe"
            | "js"
            | "jse"
            | "wsf"
            | "wsh"
            | "lnk"
            | "hta"
            | "reg"
            | "jar"
            | "dll"
            | "cpl"
            | "msc"
            | "appx"
            | "msix"
            | "url"
            | "pif"
            | "gadget"
            | "inf"
            | "scf"
            | "chm"
    )
}

pub fn is_media(mime: &str) -> bool {
    mime.starts_with("image/") || mime.starts_with("video/")
}

/// A parsed `Range: bytes=...` for a file of `len` bytes.
#[derive(Debug, PartialEq, Eq)]
pub enum RangeSpec {
    /// No usable Range header: send everything.
    Full,
    /// Inclusive start and end.
    Part(u64, u64),
    /// The range starts past the end of the file.
    Unsatisfiable,
}

pub fn parse_range(header: Option<&str>, len: u64) -> RangeSpec {
    let Some(spec) = header.and_then(|h| h.trim().strip_prefix("bytes=")) else {
        return RangeSpec::Full;
    };
    // One range only; a list is answered with the whole file, which is allowed.
    if spec.contains(',') || len == 0 {
        return RangeSpec::Full;
    }
    let Some((a, b)) = spec.split_once('-') else {
        return RangeSpec::Full;
    };
    let (a, b) = (a.trim(), b.trim());
    if a.is_empty() {
        // "-N": the last N bytes.
        return match b.parse::<u64>() {
            Ok(n) if n > 0 => RangeSpec::Part(len.saturating_sub(n), len - 1),
            _ => RangeSpec::Full,
        };
    }
    let Ok(start) = a.parse::<u64>() else {
        return RangeSpec::Full;
    };
    if start >= len {
        return RangeSpec::Unsatisfiable;
    }
    let end = if b.is_empty() {
        len - 1
    } else {
        match b.parse::<u64>() {
            Ok(e) if e >= start => e.min(len - 1),
            _ => return RangeSpec::Full,
        }
    };
    RangeSpec::Part(start, end)
}

/// Percent-encode for a header or URL component (RFC 3986 unreserved stay).
pub fn pct_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Reverse of `pct_encode`; invalid input is taken literally.
pub fn pct_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let Ok(hex) = std::str::from_utf8(&b[i + 1..i + 3])
            && let Ok(v) = u8::from_str_radix(hex, 16)
        {
            out.push(v);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// `attachment; filename="..."; filename*=UTF-8''...` (or `inline`).
pub fn content_disposition(kind: &str, name: &str) -> String {
    let ascii: String = name
        .chars()
        .map(|c| {
            if c.is_ascii() && !matches!(c, '"' | '\\' | '%') {
                c
            } else {
                '_'
            }
        })
        .collect();
    format!(
        "{kind}; filename=\"{ascii}\"; filename*=UTF-8''{}",
        pct_encode(name)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_lose_paths_streams_and_other_traps() {
        assert_eq!(safe_name("holiday.jpg"), "holiday.jpg");
        assert_eq!(safe_name("..\\..\\Windows\\evil.exe"), "evil.exe");
        assert_eq!(safe_name("../../etc/passwd"), "passwd");
        assert_eq!(safe_name("C:\\Users\\me\\a.txt"), "a.txt");
        assert_eq!(safe_name("report.pdf:hidden.exe"), "report.pdfhidden.exe");
        assert_eq!(safe_name("a<b>c|d?e*f\"g.txt"), "abcdefg.txt");
        assert_eq!(safe_name("tab\there\n.txt"), "tabhere.txt");
        assert_eq!(safe_name("name. . ."), "name");
        assert_eq!(safe_name("  lead.txt  "), "lead.txt");
        assert_eq!(safe_name(".."), "file");
        assert_eq!(safe_name("..."), "file");
        assert_eq!(safe_name(""), "file");
        assert_eq!(safe_name("/"), "file");
    }

    #[test]
    fn reserved_device_names_are_prefixed() {
        assert_eq!(safe_name("CON"), "_CON");
        assert_eq!(safe_name("nul.txt"), "_nul.txt");
        assert_eq!(safe_name("com1.tar.gz"), "_com1.tar.gz");
        assert_eq!(safe_name("console.txt"), "console.txt");
    }

    #[test]
    fn long_names_keep_their_extension() {
        let n = safe_name(&format!("{}.jpeg", "x".repeat(400)));
        assert_eq!(n.chars().count(), 150);
        assert!(n.ends_with(".jpeg"));
    }

    #[test]
    fn candidates_number_before_the_extension() {
        assert_eq!(candidate("a.txt", 0), "a.txt");
        assert_eq!(candidate("a.txt", 2), "a (2).txt");
        assert_eq!(candidate("archive.tar.gz", 1), "archive.tar (1).gz");
        assert_eq!(candidate("noext", 1), "noext (1)");
        assert_eq!(candidate(".hidden", 1), ".hidden (1)");
    }

    #[test]
    fn reserving_never_returns_an_existing_file() {
        let dir = std::env::temp_dir().join(format!("sharebhai-files-{}", crate::core::now_ms()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.txt"), "mine").unwrap();
        let (p1, n1) = reserve_unique(&dir, "a.txt").unwrap();
        let (p2, n2) = reserve_unique(&dir, "a.txt").unwrap();
        assert_eq!((n1.as_str(), n2.as_str()), ("a (1).txt", "a (2).txt"));
        assert_ne!(p1, p2);
        assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "mine");
    }

    #[test]
    fn types_come_from_the_name_and_only_safe_ones_are_inline() {
        assert_eq!(mime_for("X.JPG"), "image/jpeg");
        assert_eq!(mime_for("clip.mp4"), "video/mp4");
        assert_eq!(mime_for("page.html"), "application/octet-stream");
        assert!(inline_ok("image/png") && inline_ok("video/mp4") && inline_ok("application/pdf"));
        assert!(!inline_ok("image/svg+xml"));
        assert!(!inline_ok("text/html"));
        assert!(!inline_ok("application/octet-stream"));
    }

    #[test]
    fn code_files_are_not_opened() {
        for n in ["setup.exe", "a.BAT", "x.ps1", "s.lnk", "m.js", "i.msi"] {
            assert!(runs_code(n), "{n}");
        }
        for n in ["photo.jpg", "doc.pdf", "notes.txt", "noext"] {
            assert!(!runs_code(n), "{n}");
        }
    }

    #[test]
    fn ranges() {
        assert_eq!(parse_range(None, 100), RangeSpec::Full);
        assert_eq!(parse_range(Some("bytes=0-9"), 100), RangeSpec::Part(0, 9));
        assert_eq!(parse_range(Some("bytes=90-"), 100), RangeSpec::Part(90, 99));
        assert_eq!(
            parse_range(Some("bytes=50-500"), 100),
            RangeSpec::Part(50, 99)
        );
        assert_eq!(parse_range(Some("bytes=-10"), 100), RangeSpec::Part(90, 99));
        assert_eq!(parse_range(Some("bytes=-500"), 100), RangeSpec::Part(0, 99));
        assert_eq!(
            parse_range(Some("bytes=100-"), 100),
            RangeSpec::Unsatisfiable
        );
        assert_eq!(parse_range(Some("bytes=0-1,5-6"), 100), RangeSpec::Full);
        assert_eq!(parse_range(Some("bytes=9-3"), 100), RangeSpec::Full);
        assert_eq!(parse_range(Some("items=0-1"), 100), RangeSpec::Full);
    }

    #[test]
    fn headers_and_urls_encode_names() {
        assert_eq!(pct_encode("a b/é.txt"), "a%20b%2F%C3%A9.txt");
        assert_eq!(pct_decode("a%20b%2F%C3%A9.txt"), "a b/é.txt");
        assert_eq!(pct_decode("100%"), "100%");
        let h = content_disposition("attachment", "é \"x\".txt");
        assert!(h.starts_with("attachment; filename=\"_ _x_.txt\""));
        assert!(h.ends_with("filename*=UTF-8''%C3%A9%20%22x%22.txt"));
    }
}
