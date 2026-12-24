//! Loopback ports for the tests of the workspace; the tests of the tools include this file by its path.

#![allow(dead_code)] // Each test binary uses a part.

use std::io::ErrorKind;
use std::net::TcpListener;
use std::process::{Child, Command};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{PoisonError, RwLock};

/// Keeps the listening sockets of the test process out of its children. On macOS the standard library makes a socket
/// and marks it close-on-exec in a second call, and `Command` spawns without closing the other descriptors, so a child
/// that a parallel test spawns between the two calls inherits the socket: a probe listener of [`free_port`] then goes
/// on listening in that child after the test closed its copy, and a client connects to it and receives nothing.
/// Listeners are made under the read lock and children are spawned under the write lock.
static SPAWNING: RwLock<()> = RwLock::new(());

/// Makes listening sockets that no child spawned meanwhile inherits.
pub fn listening<T>(make: impl FnOnce() -> T) -> T {
    let _guard = SPAWNING.read().unwrap_or_else(PoisonError::into_inner);
    make()
}

/// Spawns a child that inherits no listener that the test is making.
pub fn spawn(command: &mut Command) -> Child {
    let _guard = SPAWNING.write().unwrap_or_else(PoisonError::into_inner);
    command.spawn().unwrap()
}

/// A free port for a listener that the SDK or a tool binds, or for a connection that must be refused. It lies below the
/// ephemeral ranges of Windows, macOS (49152 and up) and Linux (32768 and up), so the client socket of a parallel test
/// cannot take it after this check; it is distinct within the test binary. Each address is checked on its own, since
/// macOS lets a socket bind an address next to a listener of the wildcard address of the other family; a host without
/// IPv6 skips that check.
pub fn free_port() -> u16 {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    const FIRST: u32 = 20000;
    const COUNT: u32 = 12000;
    let offset = std::process::id() % 500 * 20;
    loop {
        let port = (FIRST + (offset + NEXT.fetch_add(1, Ordering::Relaxed)) % COUNT) as u16;
        let free = listening(|| {
            TcpListener::bind(("0.0.0.0", port)).is_ok()
                && TcpListener::bind(("127.0.0.1", port)).is_ok()
                && !TcpListener::bind(("::", port)).is_err_and(|error| error.kind() == ErrorKind::AddrInUse)
        });
        if free {
            return port;
        }
    }
}
