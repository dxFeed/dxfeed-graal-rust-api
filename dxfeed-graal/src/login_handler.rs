//! Login handlers: a source of the tokens of the connections that can renew a token without a restart
//! (`QDLoginHandler`).

use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};

use dxfeed_graal_sys as sys;

use crate::auth_token::AuthToken;
use crate::error::{Result, c_string};
use crate::handle::Handle;
use crate::isolate::{self, call};
use crate::listener::LoginListener;

/// A login handler: the source of the tokens of the connections whose address selects it, which can renew a token
/// without a restart (`QDLoginHandler`).
///
/// An address selects the handler with the property `[login=callback:<name>]`, which [`address`](Self::address)
/// appends; [`DXEndpoint::connect`](crate::DXEndpoint::connect) to an address that names no live handler fails. A
/// connection keeps its handler until a connect to another address ([`reconnect`](crate::DXEndpoint::reconnect)
/// keeps it). QTP addresses and `dxlink:` addresses select a handler the same way; dxLink needs the system property
/// `dxfeed.experimental.dxlink.enable`.
///
/// The handler keeps a current token: the initial one, the last one given to [`set_token`](Self::set_token), or the
/// token of the last completed request. Every new connection and every login request of a server sends the current
/// token if it differs from the token sent before, without calling the closure. The closure is called when there is
/// no current token or the server rejected that same token; it gets a [`LoginRequest`] and the text of the server,
/// such as `LOGIN Required` or `Access denied` (`UNAUTHORIZED` for dxLink, at the first login and after a rejected
/// token alike).
///
/// The closure runs on the thread that reads the connection, which receives nothing until it returns, so it must not
/// block: it answers the request at once, or sends it to another thread that fetches a token (an HTTP request to an
/// identity provider) and answers later. The calls are serialized. A dxLink server cannot tell the closure whether it
/// rejected the current token: answer with that token only when it is known to be still valid, since an answer with a
/// rejected token is rejected again and calls the closure again.
///
/// A connection that is already authorized does not switch to a new token until it connects again: call
/// [`DXEndpoint::reconnect`](crate::DXEndpoint::reconnect) after [`set_token`](Self::set_token) to switch at once.
///
/// Dropping the handler clears its token, frees its name and fails its pending requests; afterwards the closure is not
/// running and is not called anymore, and it is dropped. Dropped from a callback of the SDK, the handler is released in
/// the background shortly after the drop returns. A connection bound to a dropped handler keeps working until it
/// connects again, and then fails to log in: keep the handler while the endpoints that use it are open, or connect
/// them to another address first.
///
/// With the cargo feature `experimental`: the SDK may change login handlers in a minor release.
///
/// ```no_run
/// # fn main() -> dxfeed_graal::Result<()> {
/// use dxfeed_graal::{AuthToken, DXEndpoint, LoginHandler};
///
/// // No initial token: the first login request of the server calls the closure.
/// let handler = LoginHandler::new(None, |request, reason| {
///     println!("login requested: {reason}");
///     // A real application fetches the token on another thread and answers there.
///     match AuthToken::create_bearer_token("<token>") {
///         Ok(token) => drop(request.complete(&token)),
///         Err(error) => drop(request.fail(&error.to_string())),
///     }
/// })?;
/// let endpoint = DXEndpoint::create()?;
/// endpoint.connect(&handler.address("demo.example.com:7300"))?;
/// // Later, before the token expires: the next connection sends the new token.
/// handler.set_token(Some(&AuthToken::create_bearer_token("<new token>")?))?;
/// # Ok(())
/// # }
/// ```
#[doc(alias = "QDLoginHandler")]
pub struct LoginHandler {
    listener: Option<LoginListener>,
    name: String,
}

// SAFETY: the methods that take `&self` use the SDK handle, which is Sync, and the name; the closure is only reached
// through the SDK, which serializes its calls, and dropped once after the release.
unsafe impl Sync for LoginHandler {}

impl LoginHandler {
    /// Creates a handler with the current token `initial_token` (`None` for none) and the closure `handler`, which
    /// answers the login requests (see the type).
    ///
    /// The handler gets a name unique in the process, `rust-<n>`; [`address`](Self::address) puts it into an
    /// address.
    pub fn new(
        initial_token: Option<&AuthToken>,
        handler: impl FnMut(LoginRequest, &str) + Send + 'static,
    ) -> Result<LoginHandler> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let name = format!("rust-{}", NEXT.fetch_add(1, Ordering::Relaxed));
        let c_name = c_string(&name, "the name")?;
        let token = initial_token.map(AuthToken::to_sdk).transpose()?;
        let token_ptr = token.as_ref().map_or(std::ptr::null_mut(), Handle::as_ptr);
        let listener = LoginListener::new(Box::new(handler), &c_name, token_ptr)?;
        Ok(LoginHandler {
            listener: Some(listener),
            name,
        })
    }

    /// The name of the handler, `rust-<n>`, which an address names with `[login=callback:<name>]`.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// `address` with the property that selects this handler appended: `host:port` gives
    /// `host:port[login=callback:<name>]`.
    ///
    /// For a multi-host address `(host1:port1)(host2:port2)`, put the property into each part with
    /// [`name`](Self::name) instead.
    pub fn address(&self, address: &str) -> String {
        format!("{address}[login=callback:{}]", self.name)
    }

    /// Replaces the current token, e.g. before the token expires; `None` clears it, so that the next connection or
    /// login request of a server calls the closure.
    ///
    /// The later connections and login requests send the new token without calling the closure; a connection that is
    /// already authorized keeps working and sends it when it connects again. An answer to a request made before this
    /// call does not bring back its own token afterwards.
    ///
    /// Clearing the token of a live connection is not recommended: when the server asks that connection for a login
    /// again, the SDK can fail it with an internal error before it calls the closure.
    #[doc(alias = "setToken")]
    pub fn set_token(&self, token: Option<&AuthToken>) -> Result<()> {
        let token = token.map(AuthToken::to_sdk).transpose()?;
        let token = token.as_ref().map_or(std::ptr::null_mut(), Handle::as_ptr);
        let handler = self.listener().as_ptr();
        // SAFETY: the handler is live, and the token is NULL or live.
        call(|t| unsafe { sys::dxfg_v4_LoginHandler_setToken(t, handler, token) })
    }

    fn listener(&self) -> &LoginListener {
        self.listener.as_ref().expect("the listener lives until the drop")
    }
}

impl Drop for LoginHandler {
    fn drop(&mut self) {
        let Some(listener) = self.listener.take() else {
            return;
        };
        if !isolate::exiting() {
            // The connections bound to a released handler would still log in with its token when they connect again;
            // without a token their login fails, so the drop ends the effect of the handler.
            let handler = listener.as_ptr();
            // SAFETY: the handler is live; NULL clears the token.
            let cleared = call(|t| unsafe { sys::dxfg_v4_LoginHandler_setToken(t, handler, std::ptr::null_mut()) });
            if let Err(error) = cleared {
                crate::ErrorManager::report_error("LoginHandler", &error);
            }
        }
        listener.release();
    }
}

impl fmt::Debug for LoginHandler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LoginHandler")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

/// A login request: a server asked a [`LoginHandler`] for a token.
///
/// Answer it once, with [`complete`](Self::complete) or [`fail`](Self::fail), from the closure of the handler or later
/// from any thread. Dropping a request without an answer fails it, as does a panic of the closure.
///
/// With the cargo feature `experimental`.
pub struct LoginRequest {
    handle: Option<Handle<sys::dxfg_v4_login_request_t>>,
}

impl LoginRequest {
    /// Takes ownership of the request handle of a call of a login handler; NULL gives `None`.
    ///
    /// # Safety
    ///
    /// `raw` must be NULL or a live request handle that the caller owns and releases nowhere else.
    pub(crate) unsafe fn from_raw(raw: *mut sys::dxfg_v4_login_request_t) -> Option<Self> {
        // SAFETY: as the caller guarantees.
        unsafe { Handle::from_raw(raw) }.map(|handle| LoginRequest { handle: Some(handle) })
    }

    /// Answers the request with `token`: the connection sends it to the server.
    ///
    /// The token also becomes the current token of the handler, unless [`LoginHandler::set_token`] or another
    /// request changed the current token after this request was made. An answer after the connection closed or after
    /// the drop of the handler goes to no connection, but still sets the current token by the same rule. If this
    /// fails, the request is failed as on a drop.
    pub fn complete(mut self, token: &AuthToken) -> Result<()> {
        let token = token.to_sdk()?;
        let request = self.as_ptr();
        let token_ptr = token.as_ptr();
        // SAFETY: the request and the token are live.
        call(|t| unsafe { sys::dxfg_v4_LoginRequest_complete(t, request, token_ptr) })?;
        self.handle.take();
        Ok(())
    }

    /// Fails the request, e.g. when no token can be obtained; the SDK logs `message`, which must not contain a secret.
    ///
    /// The SDK neither closes nor reconnects the connection: it stays connected without data until the server closes
    /// it (an unauthorized connection is closed after the authentication timeout of the server, 5 minutes by default)
    /// and it reconnects. To try again sooner, set a token with [`LoginHandler::set_token`] or clear it, then call
    /// [`DXEndpoint::reconnect`](crate::DXEndpoint::reconnect). If this fails, the request is failed as on a drop.
    pub fn fail(mut self, message: &str) -> Result<()> {
        let message = c_string(message, "the message")?;
        let request = self.as_ptr();
        // SAFETY: the request is live and the message is NUL-terminated.
        call(|t| unsafe { sys::dxfg_v4_LoginRequest_fail(t, request, message.as_ptr()) })?;
        self.handle.take();
        Ok(())
    }

    fn as_ptr(&self) -> *mut sys::dxfg_v4_login_request_t {
        self.handle.as_ref().expect("the handle lives until an answer").as_ptr()
    }
}

impl Drop for LoginRequest {
    fn drop(&mut self) {
        let Some(handle) = self.handle.take() else {
            return;
        };
        if isolate::exiting() {
            return;
        }
        let message: &std::ffi::CStr = if std::thread::panicking() {
            c"the login handler panicked"
        } else {
            c"the login request was dropped without an answer"
        };
        let request = handle.as_ptr();
        // SAFETY: the request is live and the message is NUL-terminated.
        let failed = call(|t| unsafe { sys::dxfg_v4_LoginRequest_fail(t, request, message.as_ptr()) });
        if let Err(error) = failed {
            crate::ErrorManager::report_error("LoginRequest", &error);
        }
    }
}

impl fmt::Debug for LoginRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LoginRequest").finish_non_exhaustive()
    }
}
