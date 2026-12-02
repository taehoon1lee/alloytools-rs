//! File URI <-> path conversions exactly as the Java server does them.
//! Port of `AlloyLanguageServerUtil.{filePathToUri, fileUriToPath}`:
//!   filePathToUri(p) = Paths.get(p).toUri().toString()        e.g. file:///D:/a/b%20c.als
//!   fileUriToPath(u) = new File(new URI(u)).getCanonicalPath() e.g. D:\a\b c.als

use std::path::{Path, PathBuf};

/// Characters java.net.URI leaves unquoted in a path: unreserved, `/` and `;:@&=+$,` (RFC 2396).
/// Other ASCII characters are percent-encoded; non-ASCII characters are kept (URI.toString()).
fn path_char_ok(c: char) -> bool {
    c.is_ascii_alphanumeric() || "-_.!~*'()/;:@&=+$,".contains(c) || !c.is_ascii()
}

/// Java: `Paths.get(path).toUri().toString()` (Windows: `file:///D:/dir/file.als`; a directory that exists
/// gets a trailing `/`).
pub fn path_to_uri(path: &str) -> String {
    let p = path.replace('\\', "/");
    let mut s = String::from("file://");
    if !p.starts_with('/') {
        s.push('/');
    }
    for c in p.chars() {
        if path_char_ok(c) {
            s.push(c);
        } else {
            let mut buf = [0u8; 4];
            for b in c.encode_utf8(&mut buf).bytes() {
                s.push_str(&format!("%{b:02X}"));
            }
        }
    }
    if Path::new(path).is_dir() && !s.ends_with('/') {
        s.push('/');
    }
    s
}

/// Java: `new File(path).toURI().toString()` (the form `getCompModuleForFileUri` and the folder scans get for
/// sibling files: one slash, `file:/D:/dir/file.als`). It is the uri string the server stores and publishes
/// diagnostics for, so the clearing publish of `done()` must send it back unchanged.
pub fn file_to_uri(path: &str) -> String {
    let uri = path_to_uri(path);
    match uri.strip_prefix("file:///") {
        Some(rest) => format!("file:/{rest}"),
        None => uri,
    }
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Java: `new File(new URI(uri)).getCanonicalPath()` (falls back to the absolute path when the file
/// cannot be canonicalized, like `getCanonicalPath`'s IOException branch). `None` for a non-`file:` URI
/// (Java throws a RuntimeException there).
pub fn uri_to_path(uri: &str) -> Option<String> {
    let rest = uri.strip_prefix("file:")?;
    let rest = rest.trim_start_matches('/');
    let decoded = percent_decode(rest);
    // file:///D:/x -> D:/x ; file:///home/x -> /home/x
    let raw = if decoded.len() >= 2 && decoded.as_bytes()[1] == b':' {
        decoded
    } else {
        format!("/{decoded}")
    };
    let pb = PathBuf::from(raw.replace('/', std::path::MAIN_SEPARATOR_STR));
    Some(canonical(&pb))
}

/// `File.getCanonicalPath()`: absolute, `.`/`..` removed, symlinks resolved when the file exists.
pub fn canonical(p: &Path) -> String {
    if let Ok(c) = std::fs::canonicalize(p) {
        let s = c.to_string_lossy().into_owned();
        return s.strip_prefix(r"\\?\").map(str::to_string).unwrap_or(s);
    }
    let abs = if p.is_absolute() { p.to_path_buf() } else { std::env::current_dir().unwrap_or_default().join(p) };
    let mut out = PathBuf::new();
    for comp in abs.components() {
        match comp {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                out.pop();
            }
            c => out.push(c.as_os_str()),
        }
    }
    out.to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(windows)]
    fn windows_round_trip() {
        assert_eq!(path_to_uri(r"D:\no such dir\a b.als"), "file:///D:/no%20such%20dir/a%20b.als");
        assert_eq!(uri_to_path("file:///D:/no%20such%20dir/x/../a%20b.als").unwrap(), r"D:\no such dir\a b.als");
    }

    #[test]
    fn non_file_uri_is_none() {
        assert!(uri_to_path("untitled:Untitled-1").is_none());
    }
}
