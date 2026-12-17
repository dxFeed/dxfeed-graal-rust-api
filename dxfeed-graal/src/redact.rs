//! The masking of secrets in texts: logins, passwords, tokens and the user information of an address.
//!
//! The crate masks the texts it takes from the SDK with [`redact`]: the messages and stack traces of
//! [`JavaException`](crate::JavaException), the errors of [`ErrorManager`](crate::ErrorManager), the log records of
//! [`logging`](crate::logging) and the connection errors. An application can mask its own texts, such as an address it
//! prints, with the same functions.
//!
//! ```
//! use dxfeed_graal::redact::redact;
//!
//! assert_eq!(redact("tls+me:pass@host:7300[login=abc]"), "tls+***@host:7300[login=***]");
//! ```

/// The text that replaces a secret.
const MASKED: &str = "***";

/// The keys whose values are secret, compared in lower case with the last dot-separated segment of a key.
const SECRET_KEYS: &[&str] = &["login", "user", "username", "auth"];
/// The ends of the keys whose values are secret, compared as [`SECRET_KEYS`] are.
const SECRET_KEY_SUFFIXES: &[&str] = &[
    "password",
    "passwd",
    "pwd",
    "token",
    "secret",
    "credentials",
    "passphrase",
    "authorization",
    "apikey",
    "api_key",
    "api-key",
];

/// Masks the secrets of a text in one pass from left to right: the value of a `key=value` pair, of a `key: value` pair
/// and of a JSON `"key": value` pair whose key names a login, a password, a token or another secret, and the
/// `user:password` part of an address, so that `tls+me:pass@host:7300[login=abc]` becomes
/// `tls+***@host:7300[login=***]` and `with token: abc` becomes `with token: ***`.
pub fn redact(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'=' if is_secret_key(key_before(bytes, i)) => {
                i = mask_value(bytes, i, is_scheme_key(key_before(bytes, i)), &mut out);
                continue;
            }
            b':' => {
                if let Some(key) = secret_key_before_colon(bytes, i) {
                    i = mask_value(bytes, i, is_scheme_key(key), &mut out);
                    continue;
                }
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

/// Writes the separator at index `i` (`=` or `:`), the blanks after it and the mask; returns the index after the value.
/// The value of an `Authorization` key may be a scheme and a credential, as `Basic dXNlcjpwYXNz`: both words are
/// masked.
fn mask_value(bytes: &[u8], i: usize, scheme_key: bool, out: &mut Vec<u8>) -> usize {
    out.push(bytes[i]);
    // A property may have blanks around the `=`, as `password = x`.
    let mut j = i + 1;
    while j < bytes.len() && is_blank(bytes[j]) {
        out.push(bytes[j]);
        j += 1;
    }
    out.extend_from_slice(MASKED.as_bytes());
    let brackets = in_brackets(bytes, i);
    let end = value_end(bytes, j, brackets);
    // A scheme is a word of letters, unlike `entitle:abc` or a mask written before.
    let scheme = end > j && bytes[j..end].iter().all(u8::is_ascii_alphabetic);
    let credential = end + 1;
    if scheme_key
        && scheme
        && bytes.get(end).is_some_and(|&c| is_blank(c))
        && bytes
            .get(credential)
            .is_some_and(|&c| !is_space(c) && !matches!(c, b',' | b']' | b'"' | b'\''))
    {
        return value_end(bytes, credential, brackets);
    }
    end
}

/// The secret key that the `:` at index `i` ends, in a `token: value` pair or in a JSON `"password": "value"` pair: a
/// key in quotes, or a key with a blank after the `:`, so that the `user:password` of an address and a time such as
/// `12:00` stay.
fn secret_key_before_colon(bytes: &[u8], i: usize) -> Option<&[u8]> {
    // JSON may have blanks before the `:`, as `"password" : "x"`.
    let mut end = i;
    while end > 0 && is_blank(bytes[end - 1]) {
        end -= 1;
    }
    let key = match end.checked_sub(1).map(|before| bytes[before]) {
        Some(quote @ (b'"' | b'\'')) => {
            let end = end - 1;
            let mut k = end;
            while k > 0 && is_key_char(bytes[k - 1]) {
                k -= 1;
            }
            (k > 0 && bytes[k - 1] == quote).then(|| &bytes[k..end])?
        }
        Some(_) if bytes.get(i + 1).is_some_and(|&c| is_blank(c)) => key_before(bytes, i),
        _ => return None,
    };
    is_secret_key(key).then_some(key)
}

/// Whether the value of the key is a scheme and a credential, as that of an `Authorization` header.
fn is_scheme_key(key: &[u8]) -> bool {
    let last = key.iter().rposition(|&c| c == b'.').map_or(key, |dot| &key[dot + 1..]);
    let last = last.to_ascii_lowercase();
    last == b"auth" || last.ends_with(b"authorization")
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

/// Whether the `=` at index `i` is inside the brackets of the properties of an address, as `host:7300[password=x]`:
/// an opening bracket before it is not closed yet.
fn in_brackets(bytes: &[u8], i: usize) -> bool {
    let open = bytes[..i].iter().rposition(|&c| c == b'[');
    let close = bytes[..i].iter().rposition(|&c| c == b']');
    open > close
}

/// The index after the value that starts at index `j`: a quoted value ends after its closing quote, an escaped quote
/// aside, or at the end of the text without one; another value ends before a comma, a closing bracket, a quote, a space
/// or a `}` (of a JSON object or of a Java `toString`), and in `brackets` it ends only before a comma, a closing
/// bracket, a quote or a line break, since a password may have blanks.
fn value_end(bytes: &[u8], j: usize, brackets: bool) -> usize {
    if let Some(&quote) = bytes.get(j).filter(|&&c| c == b'"' || c == b'\'') {
        // A backslash escapes a quote inside the value, as in JSON.
        let mut k = j + 1;
        while k < bytes.len() {
            match bytes[k] {
                b'\\' => k += 2,
                c if c == quote => return k + 1,
                _ => k += 1,
            }
        }
        return bytes.len();
    }
    let ends =
        |c: u8| matches!(c, b',' | b']' | b'"' | b'\'' | b'\n' | b'\r') || (!brackets && (is_space(c) || c == b'}'));
    let mut j = j;
    while j < bytes.len() && !ends(bytes[j]) {
        j += 1;
    }
    j
}

/// Masks the secrets of the arguments of a command line or of the items of a list. Unlike [`redact`] of a whole text,
/// the value of a secret property or option is the rest of its argument, blanks and commas included, as in
/// `-Ddxfeed.password=a b,c`; and the argument after a secret option without a value, as `x` in `--password x`, is
/// masked whole.
pub fn redact_arguments<S: AsRef<str>>(arguments: &[S]) -> Vec<String> {
    let mut masked = Vec::with_capacity(arguments.len());
    let mut secret_next = false;
    for argument in arguments {
        let argument = argument.as_ref();
        if std::mem::take(&mut secret_next) {
            masked.push(MASKED.to_owned());
            continue;
        }
        match argument.find('=') {
            Some(eq) if is_whole_secret_key(&argument[..eq]) => {
                let value = &argument[eq + 1..];
                let blanks = value.len() - value.trim_start_matches([' ', '\t']).len();
                masked.push(format!("{}={}{MASKED}", &argument[..eq], &value[..blanks]));
            }
            None if argument.starts_with('-') && is_whole_secret_key(argument) => {
                secret_next = true;
                masked.push(argument.to_owned());
            }
            _ => masked.push(redact(argument)),
        }
    }
    masked
}

/// Whether the whole `text`, without the blanks around it, is a key whose value is secret.
fn is_whole_secret_key(text: &str) -> bool {
    let key = text.trim_matches([' ', '\t']).as_bytes();
    key.iter().all(|&c| is_key_char(c)) && is_secret_key(key)
}

fn is_user_info_boundary(c: u8) -> bool {
    matches!(c, b'(' | b')' | b'=' | b',' | b'[' | b']' | b'"' | b'\'') || is_space(c)
}

/// Where the user information of an address starts in the output written before an `@`: after a scheme (`//`), a
/// codec (`+`) or a path (`/`) within the fragment after the last boundary character. There is user information when
/// it has a colon, that is a password, or when it follows the `//` of a URL, as a token in `wss://token@host`.
fn user_info_start(out: &[u8]) -> Option<usize> {
    let mut f = out.len();
    while f > 0 && !is_user_info_boundary(out[f - 1]) {
        f -= 1;
    }
    let fragment = &out[f..];
    let slashes = fragment.windows(2).rposition(|w| w == b"//");
    let mut start = slashes.map_or(0, |slashes| slashes + 2);
    // The user information of a URL ends its authority, before any path: an `@` in the path is not its end.
    if slashes.is_some() && fragment[start..].contains(&b'/') {
        return None;
    }
    let Some(colon) = fragment[start..].iter().position(|&c| c == b':') else {
        let url_user = slashes.is_some() && start < fragment.len();
        return url_user.then_some(f + start);
    };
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
            (
                "host:7300[password=a b,login=c d] failed",
                "host:7300[password=***,login=***] failed",
            ),
            ("x[a=1] password=a b", "x[a=1] password=*** b"),
            ("dxlink:wss://t0ken@host/dxlink-ws", "dxlink:wss://***@host/dxlink-ws"),
            ("https://t0ken@host:443", "https://***@host:443"),
            ("Authorization: Basic dXNlcjpwYXNz", "Authorization: ***"),
            ("authorization=Bearer a.b.c next", "authorization=*** next"),
            ("Proxy-Authorization: Basic x, y", "Proxy-Authorization: ***, y"),
            ("auth: entitle:abc def", "auth: *** def"),
            (
                r#"{"password" : "a\"b", "user": "me"}"#,
                r#"{"password" : ***, "user": ***}"#,
            ),
            ("keyPassphrase=p", "keyPassphrase=***"),
            ("Login{user=me, password=x}", "Login{user=***, password=***}"),
            // The example of the README.
            ("me:pass@host:7300[login=entitle:abc]", "***@host:7300[login=***]"),
            (
                "Using auth scheme 'entitle' with token: abc def",
                "Using auth scheme 'entitle' with token: *** def",
            ),
            ("Password:\tx, user: me", "Password:\t***, user: ***"),
            (
                r#"{"password":"a b","user": 'me',"name":"x"}"#,
                r#"{"password":***,"user": ***,"name":"x"}"#,
            ),
        ] {
            assert_eq!(redact(text), expected, "{text}");
            // The crate masks some texts twice, as the message of an exception that it reports.
            assert_eq!(redact(expected), expected, "{expected}");
        }
    }

    #[test]
    fn arguments_are_masked() {
        for (arguments, expected) in [
            (
                &["-Ddxfeed.password=a b,c", "-Duser=me", "--login = me"][..],
                &["-Ddxfeed.password=***", "-Duser=***", "--login = ***"][..],
            ),
            (&["--password", "a b", "x"][..], &["--password", "***", "x"][..]),
            (&["-p", "a=1,token=t u"][..], &["-p", "a=1,token=*** u"][..]),
            (
                &["password=a", "host:7300[login=b c]"][..],
                &["password=***", "host:7300[login=***]"][..],
            ),
            (
                &["password", "x", "-Dname=a b", "--token"][..],
                &["password", "x", "-Dname=a b", "--token"][..],
            ),
        ] {
            assert_eq!(redact_arguments(arguments), expected, "{arguments:?}");
        }
    }

    #[test]
    fn other_texts_stay() {
        for text in [
            "Quote{AAPL, bid=1.5@Q}",
            "keyStore=a.jks",
            "user@host:7300",
            "https://host/a@b wss://@host",
            "no secrets here",
            "=x",
            "-D=x -Dname=x --=x",
            "Ünïcode@host:1 ü=ü",
            "at 12:00 user:me login:x token:",
            "Caused by: java.net.ConnectException: refused",
            r#"{"name": "token"}"#,
            "https://host:8080/a@b",
            "Authorization required",
        ] {
            assert_eq!(redact(text), text);
        }
    }
}
