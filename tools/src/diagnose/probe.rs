//! The network probe: the DNS lookup of a host and a TCP connect to each of its IP addresses.

use std::io;
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// The greatest number of the IP addresses of a host that are probed.
pub const MAX_PROBED_IPS: usize = 16;

/// The timeout of the DNS lookup and of each TCP connect.
pub const PROBE_TIMEOUT: Duration = Duration::from_secs(3);

/// The result of a TCP connect to an IP address.
#[derive(Debug)]
pub struct IpProbe {
    pub ip: String,
    pub elapsed: Duration,
    /// Why the connect failed; `None` when it succeeded.
    pub error: Option<String>,
}

/// The result of the probe of a host.
#[derive(Debug)]
pub struct HostProbe {
    /// The number of the IP addresses of the host; only the first [`MAX_PROBED_IPS`] are in `ips`.
    pub resolved: usize,
    pub ips: Vec<IpProbe>,
}

/// Resolves the host and opens a TCP connection to the port of each of its IP addresses, at most [`MAX_PROBED_IPS`]
/// of them, one at a time with the timeout each; a connection is closed at once and nothing is sent. The error is why
/// the host did not resolve.
pub fn probe_host(host: &str, port: u16, timeout: Duration) -> Result<HostProbe, String> {
    let addresses = resolve(host, port, timeout)?;
    let resolved = addresses.len();
    let ips = addresses
        .into_iter()
        .take(MAX_PROBED_IPS)
        .map(|address| {
            let start = Instant::now();
            let result = TcpStream::connect_timeout(&address, timeout);
            IpProbe {
                ip: address.ip().to_string(),
                elapsed: start.elapsed(),
                error: result.err().map(|error| error_text(&error, timeout)),
            }
        })
        .collect();
    Ok(HostProbe { resolved, ips })
}

/// The IP addresses of the host in the order of the resolver. The standard lookup has no timeout, so it runs in a
/// thread that is left behind when the time is up.
fn resolve(host: &str, port: u16, timeout: Duration) -> Result<Vec<SocketAddr>, String> {
    let (sender, receiver) = mpsc::channel();
    let target = (host.to_owned(), port);
    std::thread::Builder::new()
        .name("DiagnoseDns".to_owned())
        .spawn(move || {
            let _ = sender.send(target.to_socket_addrs().map(Iterator::collect::<Vec<_>>));
        })
        .map_err(|error| error.to_string())?;
    match receiver.recv_timeout(timeout) {
        Ok(Ok(addresses)) if addresses.is_empty() => Err("no addresses".to_owned()),
        Ok(Ok(addresses)) => Ok(addresses),
        Ok(Err(error)) => Err(error_text(&error, timeout)),
        Err(_) => Err(timed_out(timeout)),
    }
}

fn timed_out(timeout: Duration) -> String {
    format!("timed out after {} ms", timeout.as_millis())
}

/// The text of a network error; the address is in the report already.
fn error_text(error: &io::Error, timeout: Duration) -> String {
    match error.kind() {
        io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock => timed_out(timeout),
        _ => error.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn a_name_that_does_not_resolve() {
        let error = probe_host("diagnose-test.invalid", 7300, Duration::from_secs(1)).unwrap_err();
        assert!(!error.is_empty());
    }

    #[test]
    fn a_listening_port_and_a_closed_one() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let open = probe_host("127.0.0.1", port, PROBE_TIMEOUT).unwrap();
        assert_eq!(open.resolved, 1);
        assert_eq!(open.ips[0].ip, "127.0.0.1");
        assert!(open.ips[0].error.is_none(), "{open:?}");
        drop(listener);
        let closed = probe_host("127.0.0.1", port, PROBE_TIMEOUT).unwrap();
        assert!(closed.ips[0].error.is_some(), "{closed:?}");
    }
}
