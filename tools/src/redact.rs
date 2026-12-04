//! The masking of the secrets in the texts that the tools print or write: logins, passwords, tokens and the user
//! information of an address.

/// The text that replaces a secret.
const MASKED: &str = "***";

/// The keys whose values are secret, compared in lower case with the last dot-separated segment of a key.
const SECRET_KEYS: &[&str] = &["login", "user", "username", "auth", "authorization"];
/// The ends of the keys whose values are secret, compared as [`SECRET_KEYS`] are.
const SECRET_KEY_SUFFIXES: &[&str] = &[
    "password",
    "passwd",
    "pwd",
    "token",
    "secret",
    "credentials",
    "apikey",
    "api_key",
    "api-key",
];

/// Masks the secrets of a text in one pass from left to right: the value of a `key=value` pair whose key names a
/// login, a password, a token or another secret, and the `user:password` part of an address, so that
/// `tls+me:pass@host:7300[login=abc]` becomes `tls+***@host:7300[login=***]`.
pub fn redact(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'=' if is_secret_key(key_before(bytes, i)) => {
                out.push(b'=');
                // A property may have blanks around the `=`, as `password = x`.
                let mut j = i + 1;
                while j < bytes.len() && is_blank(bytes[j]) {
                    out.push(bytes[j]);
                    j += 1;
                }
                out.extend_from_slice(MASKED.as_bytes());
                i = value_end(bytes, j);
                continue;
            }
            b'@' => {
                if let Some(start) = user_info_start(&out) {
                    let last = last_at_before_boundary(bytes, i);
                    out.truncate(start);
                    out.extend_from_slice(MASKED.as_bytes());
                    out.push(b'@');
                    i = last + 1;
                    continue;
                }
            }
            _ => {}
        }
        out.push(bytes[i]);
        i += 1;
    }
    // Only whole ASCII runs are dropped, so the result stays UTF-8.
    String::from_utf8(out).unwrap_or_else(|error| String::from_utf8_lossy(error.as_bytes()).into_owned())
}

fn is_key_char(c: u8) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-')
}

fn is_space(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)
}

fn is_blank(c: u8) -> bool {
    matches!(c, b' ' | b'\t')
}

/// The key that ends at the `=` at index `i`, before the blanks in front of the `=`.
fn key_before(bytes: &[u8], i: usize) -> &[u8] {
    let mut end = i;
    while end > 0 && is_blank(bytes[end - 1]) {
        end -= 1;
    }
    let mut k = end;
    while k > 0 && is_key_char(bytes[k - 1]) {
        k -= 1;
    }
    &bytes[k..end]
}

fn is_secret_key(key: &[u8]) -> bool {
    // A property or an option of a command line: `-Duser=me`, `--login=me`.
    let key = match key.strip_prefix(b"-D") {
        Some(property) => property,
        None => &key[key.iter().take_while(|&&c| c == b'-').count()..],
    };
    if key.is_empty() {
        return false;
    }
    let last = key.iter().rposition(|&c| c == b'.').map_or(key, |dot| &key[dot + 1..]);
    let last = last.to_ascii_lowercase();
    SECRET_KEYS.iter().any(|exact| last == exact.as_bytes())
        || SECRET_KEY_SUFFIXES
            .iter()
            .any(|suffix| last.ends_with(suffix.as_bytes()))
}

/// The index after the value that starts at index `j`: a quoted value ends after its closing quote, or at the end of
/// the text without one; another value ends before a comma, a closing bracket, a quote or a space.
fn value_end(bytes: &[u8], j: usize) -> usize {
    if let Some(&quote) = bytes.get(j).filter(|&&c| c == b'"' || c == b'\'') {
        return match bytes[j + 1..].iter().position(|&c| c == quote) {
            Some(end) => j + 1 + end + 1,
            None => bytes.len(),
        };
    }
    let mut j = j;
    while j < bytes.len() && !matches!(bytes[j], b',' | b']' | b'"' | b'\'') && !is_space(bytes[j]) {
        j += 1;
    }
    j
}

fn is_user_info_boundary(c: u8) -> bool {
    matches!(c, b'(' | b')' | b'=' | b',' | b'[' | b']' | b'"' | b'\'') || is_space(c)
}

/// Where the user information of an address starts in the output written before an `@`: after a scheme (`//`), a
/// codec (`+`) or a path (`/`) within the fragment after the last boundary character. There is user information only
/// when it has a colon, that is a password.
fn user_info_start(out: &[u8]) -> Option<usize> {
    let mut f = out.len();
    while f > 0 && !is_user_info_boundary(out[f - 1]) {
        f -= 1;
    }
    let fragment = &out[f..];
    let mut start = fragment
        .windows(2)
        .rposition(|w| w == b"//")
        .map_or(0, |slashes| slashes + 2);
    let colon = fragment[start..].iter().position(|&c| c == b':')?;
    if let Some(cut) = fragment[start..start + colon]
        .iter()
        .rposition(|&c| c == b'+' || c == b'/')
    {
        start += cut + 1;
    }
    Some(f + start)
}

/// The index of the last `@` from index `i` up to the next boundary character: a password may contain `@`.
fn last_at_before_boundary(bytes: &[u8], i: usize) -> usize {
    let mut last = i;
    for (j, &c) in bytes.iter().enumerate().skip(i) {
        if is_user_info_boundary(c) {
            break;
        }
        if c == b'@' {
            last = j;
        }
    }
    last
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secrets_are_masked() {
        for (text, expected) in [
            (
                "host:7300[login=abc,password=s3cr3t]",
                "host:7300[login=***,password=***]",
            ),
            ("host:7300[Password=abc]", "host:7300[Password=***]"),
            (
                "x[dxfeed.password=abc,dxfeed.user=me]",
                "x[dxfeed.password=***,dxfeed.user=***]",
            ),
            ("token=abc def", "token=*** def"),
            ("password=\"a b\" next", "password=*** next"),
            ("password='a,b'", "password=***"),
            ("password=\"open", "password=***"),
            ("host:7300[password=a;b)c,login=d]", "host:7300[password=***,login=***]"),
            (
                "trustStorePassword=x1 authToken=y apiKey=z",
                "trustStorePassword=*** authToken=*** apiKey=***",
            ),
            ("clientSecret=s keyStorePwd=p", "clientSecret=*** keyStorePwd=***"),
            ("tls+me:s3cr3t@host:7300", "tls+***@host:7300"),
            ("me:p@ss@host:7300", "***@host:7300"),
            ("dxlink:wss://me:p:ss@host/dxlink-ws", "dxlink:wss://***@host/dxlink-ws"),
            (
                "ssl[trustStore=a.jks]+me:x@host:7300",
                "ssl[trustStore=a.jks]+***@host:7300",
            ),
            ("(me:x@a:1,b:2)", "(***@a:1,b:2)"),
            (
                "connect to me:p/+@x@host:7300 failed",
                "connect to ***@host:7300 failed",
            ),
            ("password=", "password=***"),
            ("dxfeed.password = s3cr3t", "dxfeed.password = ***"),
            ("user\t=\tme, x", "user\t=\t***, x"),
            ("api_key=a x-api-key=b", "api_key=*** x-api-key=***"),
            ("-Duser=me -Dlogin=me", "-Duser=*** -Dlogin=***"),
            ("--login=me -Dauth=x", "--login=*** -Dauth=***"),
        ] {
            assert_eq!(redact(text), expected, "{text}");
        }
    }

    #[test]
    fn other_texts_stay() {
        for text in [
            "Quote{AAPL, bid=1.5@Q}",
            "keyStore=a.jks",
            "user@host:7300",
            "no secrets here",
            "=x",
            "-D=x -Dname=x --=x",
            "Ünïcode@host:1 ü=ü",
        ] {
            assert_eq!(redact(text), text);
        }
    }
}
