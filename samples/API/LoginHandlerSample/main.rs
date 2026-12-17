//! Demonstrates how a login handler gives a connection an auth token whenever the server asks for one, and how the
//! application renews the token without a restart and without a new address.
//!
//! Usage: `cargo run --features experimental --bin LoginHandlerSample -- [local | <address> [<token>]] [<symbol>]
//! [<seconds>]`
//!
//! Without arguments (or with `local`) the sample starts a publisher on a free loopback port that requires a login, so
//! it runs without a network. The token is the value of an HTTP `Authorization` header, such as `"Bearer <token>"`,
//! taken from the environment variable `AUTH_TOKEN` or, without it, from `<token>`; the sample never prints it, and it
//! prints the address with its logins and passwords masked. A token on the command line is visible to the other
//! processes of the machine and may stay in the shell history: an application gets it from a token service or a
//! protected file. Login handlers need the cargo feature `experimental`.

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::net::TcpListener;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use dxfeed_graal::event::Quote;
use dxfeed_graal::redact::redact;
use dxfeed_graal::{AuthToken, DXEndpoint, LoginHandler, LoginRequest, Role};

/// How often the sample renews the token, in seconds.
const RENEWAL_SECONDS: u64 = 3;

/// The environment variable of the token. Not `DXFEED_`: the SDK sets those as system properties.
const TOKEN_VARIABLE: &str = "AUTH_TOKEN";

fn main() -> dxfeed_graal::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let local = args.first().is_none_or(|first| first == "local");
    // A token in the environment stays out of the command line, where the other processes see it.
    let env_token = std::env::var(TOKEN_VARIABLE).ok().filter(|token| !token.is_empty());
    let token_arguments = usize::from(!local && env_token.is_none());
    if !local && args.len() < 1 + token_arguments {
        println!("Usage: LoginHandlerSample [local | <address> [<token>]] [<symbol>] [<seconds>]");
        println!("The token comes from the environment variable {TOKEN_VARIABLE}, or from <token> without it.");
        return Ok(());
    }
    let next = if local { 1 } else { 1 + token_arguments };
    let symbol = args.get(next).map_or("AAPL", String::as_str).to_owned();
    let seconds = match args.get(next + 1) {
        Some(seconds) => seconds.parse().expect("the number of seconds"),
        None => 10,
    };

    let mut server = if local { Some(LocalServer::start()?) } else { None };
    let service = Arc::new(TokenService::new(match &server {
        Some(server) => server.issuer(),
        None => {
            let token = env_token.unwrap_or_else(|| args[1].clone());
            Box::new(move || AuthToken::value_of(&token))
        }
    }));

    // The closure of the handler runs on the thread that reads the connection, which receives nothing until the
    // closure returns. It must not block, so it sends the request to a thread that fetches the token and answers it.
    let (requests, received) = mpsc::channel::<LoginRequest>();
    let answering = Arc::clone(&service);
    thread::spawn(move || {
        for request in received {
            answer(&answering, request);
        }
    });

    // No initial token: the first login request of the server calls the closure.
    let handler = LoginHandler::new(None, move |request, reason| {
        println!("Login requested: {reason}");
        let _ = requests.send(request);
    })?;

    let endpoint = DXEndpoint::create()?;
    let subscription = endpoint.get_feed().create_subscription::<Quote>()?;
    subscription.add_event_listener(|quotes| {
        for quote in quotes {
            println!("{quote}");
        }
    })?;
    subscription.add_symbols([symbol.as_str()])?;

    // Adds [login=callback:<name>] to the address, so the connection asks this handler for its tokens.
    let address = match &server {
        Some(server) => {
            let address = handler.address(server.address());
            println!("Connecting to {address}");
            address
        }
        None => {
            // An address from the command line may carry a user and a password: the sample prints it masked.
            println!(
                "Connecting to {} through the handler {}",
                redact(&args[0]),
                handler.name()
            );
            handler.address(&args[0])
        }
    };
    endpoint.connect(&address)?;

    for second in 1..=seconds {
        thread::sleep(Duration::from_secs(1));
        if let Some(server) = &mut server {
            server.publish(&symbol)?;
        }
        if second % RENEWAL_SECONDS != 0 {
            continue;
        }
        if let Some(server) = &server {
            // The identity provider issues a new token before the old one expires.
            server.rotate_password();
        }

        // Renews the token: later connections and later login requests send it without a call of the closure.
        let Some(token) = service.fetch_new()? else {
            println!("The token service has no new token: the current one stays");
            continue;
        };
        handler.set_token(Some(&token))?;
        println!("Token renewed");

        match &mut server {
            Some(server) => {
                // The old token expires: the local server restarts and accepts only the new one, and the connection
                // reconnects with the new token without a call of the closure.
                server.expire_old_tokens()?;
                println!("The server accepts only the new token now");
            }
            // Switches the live connection to the new token at once.
            None => endpoint.reconnect()?,
        }
    }

    // The endpoint closes before the handler is dropped, so its connections stop asking the handler.
    endpoint.close()?;
    drop(handler);
    Ok(())
}

/// Fetches a token for the request and answers it.
fn answer(service: &TokenService, request: LoginRequest) {
    let answered = match service.fetch_new() {
        Ok(Some(token)) => request.complete(&token).map(|()| "Login answered with a new token"),
        // Never answer with the token that the server has just rejected: it would be rejected again and ask again. A
        // failed request leaves the connection without data until the server closes it, or until the application sets
        // a new token with set_token() and calls reconnect().
        Ok(None) => request.fail("no new token").map(|()| "Login failed: no new token"),
        // The text of an error may hold a token, so the sample does not print it.
        Err(_) => request
            .fail("the token service failed")
            .map(|()| "Login failed: the token service failed"),
    };
    match answered {
        Ok(message) => println!("{message}"),
        Err(_) => println!("The login request could not be answered"),
    }
}

/// A source of tokens, such as the identity provider of the application.
type Issuer = Box<dyn Fn() -> dxfeed_graal::Result<AuthToken> + Send + Sync>;

/// Stands for the token service of the application, such as an HTTP request to an identity provider: it takes time, so
/// it never runs in the closure of the handler.
struct TokenService {
    issue: Issuer,
    last: Mutex<Option<AuthToken>>,
}

impl TokenService {
    fn new(issue: Issuer) -> Self {
        TokenService {
            issue,
            last: Mutex::new(None),
        }
    }

    /// Gets a new token, or `None` when the service gives the token it gave before: the closure of the handler is
    /// called again with that token when the server rejected it.
    fn fetch_new(&self) -> dxfeed_graal::Result<Option<AuthToken>> {
        thread::sleep(Duration::from_millis(300));
        let token = (self.issue)()?;
        let mut last = self.last.lock().unwrap();
        if last.as_ref() == Some(&token) {
            return Ok(None);
        }
        *last = Some(token.clone());
        Ok(Some(token))
    }
}

/// The passwords of the local server: the one it accepts and the newest one, which the next tokens get.
struct Passwords {
    accepted: String,
    newest: String,
}

/// A publisher on a free loopback port that requires the basic login of the user `demo`, for a run without a server.
/// It also stands for the identity provider: it issues the tokens and rotates the password.
struct LocalServer {
    address: String,
    port: u16,
    passwords: Arc<Mutex<Passwords>>,
    publisher: DXEndpoint,
    /// The number of quotes published, which gives the next price.
    published: u32,
}

impl LocalServer {
    const USER: &str = "demo";

    fn start() -> dxfeed_graal::Result<Self> {
        let port = TcpListener::bind("127.0.0.1:0")
            .and_then(|listener| listener.local_addr())
            .expect("a free loopback port")
            .port();
        let password = new_password();
        let publisher = Self::listen(port, &password)?;
        Ok(LocalServer {
            // A short reconnect delay, so that the reconnects of the sample show at once.
            address: format!("127.0.0.1:{port}[reconnectDelay=500]"),
            port,
            passwords: Arc::new(Mutex::new(Passwords {
                accepted: password.clone(),
                newest: password,
            })),
            publisher,
            published: 0,
        })
    }

    fn address(&self) -> &str {
        &self.address
    }

    /// Issues the tokens of the newest password.
    fn issuer(&self) -> Issuer {
        let passwords = Arc::clone(&self.passwords);
        Box::new(move || AuthToken::create_basic_token(Self::USER, &passwords.lock().unwrap().newest))
    }

    /// Makes a new password, which the next tokens get; the server still accepts the old one.
    fn rotate_password(&self) {
        self.passwords.lock().unwrap().newest = new_password();
    }

    /// Restarts the server on the same port with the newest password, so that it no longer accepts the old tokens.
    fn expire_old_tokens(&mut self) -> dxfeed_graal::Result<()> {
        self.publisher.close_and_await_termination()?;
        let password = {
            let mut passwords = self.passwords.lock().unwrap();
            passwords.accepted = passwords.newest.clone();
            passwords.accepted.clone()
        };
        self.publisher = Self::listen(self.port, &password)?;
        Ok(())
    }

    fn publish(&mut self, symbol: &str) -> dxfeed_graal::Result<()> {
        self.published += 1;
        // In cents, so that the prices print without a binary rounding error.
        let cents = 10_000.0 + f64::from(self.published);
        let mut quote = Quote::new(symbol);
        quote.bid_price = cents / 100.0;
        quote.ask_price = (cents + 1.0) / 100.0;
        self.publisher.get_publisher().publish_events(&[quote.into()])
    }

    fn listen(port: u16, password: &str) -> dxfeed_graal::Result<DXEndpoint> {
        let publisher = DXEndpoint::create_with_role(Role::Publisher)?;
        publisher.connect(&format!(":{port}[bindAddr=127.0.0.1,auth={}:{password}]", Self::USER))?;
        Ok(publisher)
    }
}

impl Drop for LocalServer {
    fn drop(&mut self) {
        let _ = self.publisher.close();
    }
}

/// A new random password: the Rust standard library has no random number generator, but each `RandomState` has new
/// random keys, which is enough for a sample.
fn new_password() -> String {
    let random = || RandomState::new().build_hasher().finish();
    format!("{:016x}{:016x}", random(), random())
}
