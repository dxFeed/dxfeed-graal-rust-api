//! The splitting of an address into the host:port sockets that the network probe checks.

/// The reasons of a part of an address that is not probed.
pub const SKIP_IPV6: &str = "an IPv6 literal is not probed";
pub const SKIP_NOT_SOCKET: &str = "not a host:port socket address";
pub const SKIP_NO_PORT: &str = "no port";
pub const SKIP_SERVER: &str = "a server address (no host)";
pub const SKIP_PORT_RANGE: &str = "a range of ports";
pub const SKIP_OUT_OF_RANGE: &str = "the port is out of range";

/// A part of an address: a socket to probe, or a part that is skipped with the reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    /// The part as written, trimmed, with its properties.
    pub part: String,
    pub socket: Result<(String, u16), &'static str>,
}

/// Splits an address into the parts to probe: the addresses separated by commas, also within a group in parentheses,
/// without the properties in brackets, the codecs before `+` and the user information before `@`. Only a host:port
/// socket address is probed: a server address, a tape file, a dxLink URL, a range of ports and an IPv6 literal are
/// skipped.
pub fn split_address(address: &str) -> Vec<Target> {
    let mut targets = Vec::new();
    for part in split_top_level(address) {
        if part.starts_with('(')
            && let Some(end) = matching_paren(part)
        {
            targets.extend(split_address(&part[1..end]));
            continue;
        }
        targets.push(split_part(part));
    }
    targets
}

/// Splits the text by the commas outside parentheses and brackets and drops the empty parts.
fn split_top_level(text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let (mut parens, mut brackets, mut start) = (0, 0, 0);
    for (i, c) in text.bytes().enumerate() {
        match c {
            b'(' => parens += 1,
            b')' => parens -= 1,
            b'[' => brackets += 1,
            b']' => brackets -= 1,
            b',' if parens <= 0 && brackets <= 0 => {
                parts.push(text[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    parts.push(text[start..].trim());
    parts.retain(|part| !part.is_empty());
    parts
}

/// The index of the parenthesis that closes the one at index 0.
fn matching_paren(text: &str) -> Option<usize> {
    let mut depth = 0;
    for (i, c) in text.bytes().enumerate() {
        match c {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

fn split_part(part: &str) -> Target {
    Target {
        part: part.to_owned(),
        socket: socket(part),
    }
}

fn socket(part: &str) -> Result<(String, u16), &'static str> {
    // The properties in brackets go; a bracket block without `=` is an IPv6 literal.
    let mut socket = String::new();
    let mut ipv6 = false;
    let mut rest = part;
    while let Some(open) = rest.find('[') {
        socket.push_str(&rest[..open]);
        let block = &rest[open..];
        // An unclosed block takes the rest of the part.
        let (inner, next) = match block.find(']') {
            Some(end) => (&block[..end], &block[end + 1..]),
            None => (block, ""),
        };
        ipv6 |= !inner.contains('=');
        rest = next;
    }
    socket.push_str(rest);
    if ipv6 {
        return Err(SKIP_IPV6);
    }
    if socket.contains("://") {
        return Err(SKIP_NOT_SOCKET);
    }
    let socket = socket.rsplit('+').next().unwrap_or_default();
    let socket = socket.rsplit('@').next().unwrap_or_default().trim();
    let Some((host, port)) = socket.rsplit_once(':') else {
        return Err(SKIP_NO_PORT);
    };
    if host.is_empty() {
        return Err(SKIP_SERVER);
    }
    if host.contains([':', '/']) {
        return Err(SKIP_NOT_SOCKET);
    }
    if port.contains('-') {
        return Err(SKIP_PORT_RANGE);
    }
    if port.is_empty() || port.len() > 5 || !port.bytes().all(|c| c.is_ascii_digit()) {
        return Err(SKIP_NOT_SOCKET);
    }
    match port.parse::<u32>() {
        Ok(port @ 1..=65535) => Ok((host.to_owned(), port as u16)),
        _ => Err(SKIP_OUT_OF_RANGE),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(part: &str, host: &str, port: u16) -> Target {
        Target {
            part: part.to_owned(),
            socket: Ok((host.to_owned(), port)),
        }
    }

    fn skipped(part: &str, reason: &'static str) -> Target {
        Target {
            part: part.to_owned(),
            socket: Err(reason),
        }
    }

    #[test]
    fn sockets() {
        let address = "tls+gzip+user:pass@demo.example.com:7300[login=secret]";
        assert_eq!(split_address(address), [target(address, "demo.example.com", 7300)]);
        assert_eq!(
            split_address("a.example.com:1, (b.example.com:2,c.example.com:3)[user=x,password=y]"),
            [
                target("a.example.com:1", "a.example.com", 1),
                target("b.example.com:2", "b.example.com", 2),
                target("c.example.com:3", "c.example.com", 3),
            ]
        );
        let address = "ssl[trustStore=a.jks]+host.example.com:443";
        assert_eq!(split_address(address), [target(address, "host.example.com", 443)]);
        assert_eq!(split_address("(a:1"), [target("(a:1", "(a", 1)]);
        // An unclosed block that ends in a character of several bytes.
        let address = "host:7300[password=пароль";
        assert_eq!(split_address(address), [target(address, "host", 7300)]);
        assert!(split_address(" , ").is_empty());
    }

    #[test]
    fn skipped_parts() {
        for (part, reason) in [
            (":7300", SKIP_SERVER),
            ("tape:file.txt", SKIP_NOT_SOCKET),
            ("dxlink:wss://demo.example.com/dxlink-ws", SKIP_NOT_SOCKET),
            ("host:7300-7310", SKIP_PORT_RANGE),
            ("host", SKIP_NO_PORT),
            ("host:70000", SKIP_OUT_OF_RANGE),
            ("host:0", SKIP_OUT_OF_RANGE),
            ("host:123456", SKIP_NOT_SOCKET),
            ("[::1]:7300", SKIP_IPV6),
            ("host:7300[unclosed", SKIP_IPV6),
        ] {
            assert_eq!(split_address(part), [skipped(part, reason)], "{part}");
        }
    }
}
