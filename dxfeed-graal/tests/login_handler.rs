//! Login handlers, with the cargo feature `experimental`: a feed endpoint connects with `[login=callback:<name>]` to
//! a publisher endpoint on a free loopback port that requires a login (`auth=user:<password>`).

#![cfg(feature = "experimental")]

use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use dxfeed_graal::event::Quote;
use dxfeed_graal::{AuthToken, DXEndpoint, DXFeedSubscription, LoginHandler, LoginRequest, Role};

const TIMEOUT: Duration = Duration::from_secs(20);
const USER: &str = "rust";
const PASSWORD: &str = "secret";
const SYMBOL: &str = "LOGIN";

/// A local port that was free a moment ago.
fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
}

/// A token of the user with `password`.
fn token(password: &str) -> AuthToken {
    AuthToken::create_basic_token(USER, password).unwrap()
}

/// A publisher endpoint on `port` that requires a login of the user with [`PASSWORD`].
struct Server {
    endpoint: DXEndpoint,
}

impl Server {
    fn start(port: u16) -> Self {
        let endpoint = DXEndpoint::create_with_role(Role::Publisher).unwrap();
        endpoint.connect(&format!(":{port}[auth={USER}:{PASSWORD}]")).unwrap();
        Server { endpoint }
    }

    /// Publishes a quote with a new price, so that a client subscribed already gets it too.
    fn publish(&self) {
        static PRICE: AtomicUsize = AtomicUsize::new(100);
        let mut quote = Quote::new(SYMBOL);
        quote.bid_price = PRICE.fetch_add(1, Ordering::Relaxed) as f64;
        self.endpoint.get_publisher().publish_events(&[quote.into()]).unwrap();
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        // The port is free for the next server once the endpoint has terminated.
        let _ = self.endpoint.close_and_await_termination();
    }
}

/// A feed endpoint subscribed to the quotes of [`SYMBOL`], counting them.
struct Client {
    endpoint: DXEndpoint,
    _subscription: DXFeedSubscription<Quote>,
    events: Arc<AtomicUsize>,
}

impl Client {
    fn new() -> Self {
        let endpoint = DXEndpoint::create().unwrap();
        let subscription = endpoint.get_feed().create_subscription::<Quote>().unwrap();
        let events = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&events);
        subscription
            .add_event_listener(move |quotes| {
                counter.fetch_add(quotes.count(), Ordering::SeqCst);
            })
            .unwrap();
        subscription.add_symbols([SYMBOL]).unwrap();
        Client {
            endpoint,
            _subscription: subscription,
            events,
        }
    }

    fn connect(&self, handler: &LoginHandler, port: u16) -> dxfeed_graal::Result<()> {
        let address = handler.address(&format!("localhost:{port}[reconnectDelay=100]"));
        self.endpoint.connect(&address).map(drop)
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.endpoint.close();
    }
}

/// Publishes quotes until the client gets one, within `time`.
fn data_flows(server: &Server, client: &Client, time: Duration) -> bool {
    let before = client.events.load(Ordering::SeqCst);
    let deadline = Instant::now() + time;
    while Instant::now() < deadline {
        server.publish();
        if client.events.load(Ordering::SeqCst) > before {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

/// The reasons of the calls of a login handler.
struct Calls {
    reasons: Mutex<Vec<String>>,
}

impl Calls {
    fn new() -> Arc<Self> {
        Arc::new(Calls {
            reasons: Mutex::new(Vec::new()),
        })
    }

    fn record(&self, reason: &str) {
        self.reasons.lock().unwrap().push(reason.to_owned());
    }

    fn count(&self) -> usize {
        self.reasons.lock().unwrap().len()
    }

    fn all(&self) -> Vec<String> {
        self.reasons.lock().unwrap().clone()
    }

    fn reason(&self, index: usize) -> String {
        self.reasons.lock().unwrap().get(index).cloned().unwrap_or_default()
    }
}

/// A handler that records its calls and answers each with `answer`.
fn handler(
    calls: &Arc<Calls>,
    initial_token: Option<&AuthToken>,
    mut answer: impl FnMut(LoginRequest) + Send + 'static,
) -> LoginHandler {
    let calls = Arc::clone(calls);
    LoginHandler::new(initial_token, move |request, reason| {
        calls.record(reason);
        answer(request);
    })
    .unwrap()
}

/// A handler that records its calls and sends the requests to the returned receiver.
fn storing_handler(calls: &Arc<Calls>) -> (LoginHandler, Receiver<LoginRequest>) {
    let (sender, requests) = mpsc::channel();
    let handler = handler(calls, None, move |request| {
        let _ = sender.send(request);
    });
    (handler, requests)
}

#[test]
fn a_handler_without_a_token_answers_in_its_call_then_the_data_flows() {
    let port = free_port();
    let calls = Calls::new();
    let handler = handler(&calls, None, |request| request.complete(&token(PASSWORD)).unwrap());
    let server = Server::start(port);
    let client = Client::new();

    client.connect(&handler, port).unwrap();
    assert!(data_flows(&server, &client, TIMEOUT));
    assert_eq!(calls.count(), 1);
    assert!(calls.reason(0).starts_with("LOGIN"), "{}", calls.reason(0));
}

#[test]
fn another_thread_answers_the_request_later() {
    let port = free_port();
    let calls = Calls::new();
    let (handler, requests) = storing_handler(&calls);
    let server = Server::start(port);
    let client = Client::new();

    client.connect(&handler, port).unwrap();
    let request = requests.recv_timeout(TIMEOUT).unwrap();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(200));
        request.complete(&token(PASSWORD))
    })
    .join()
    .unwrap()
    .unwrap();
    assert!(data_flows(&server, &client, TIMEOUT));
    assert_eq!(calls.count(), 1);
}

#[test]
fn a_handler_with_an_initial_token_is_not_called() {
    let port = free_port();
    let calls = Calls::new();
    let handler = handler(&calls, Some(&token(PASSWORD)), drop);
    let server = Server::start(port);
    let client = Client::new();

    client.connect(&handler, port).unwrap();
    assert!(data_flows(&server, &client, TIMEOUT));
    assert_eq!(calls.count(), 0);
}

#[test]
fn a_rejected_token_leads_to_a_second_call_with_the_reason_of_the_server() {
    let port = free_port();
    let calls = Calls::new();
    let handler = handler(&calls, Some(&token("wrong")), |request| {
        request.complete(&token(PASSWORD)).unwrap()
    });
    let server = Server::start(port);
    let client = Client::new();

    client.connect(&handler, port).unwrap();
    assert!(data_flows(&server, &client, TIMEOUT));
    // Now and then the server repeats the reason in the descriptor that follows the accepted token, and the
    // handler is called again on the same connection.
    let reasons = calls.all();
    assert!(
        !reasons.is_empty() && reasons.iter().all(|reason| reason.contains("Access denied")),
        "{reasons:?}"
    );

    // Neither the reason nor the handler shows the rejected token or its password.
    let secret = token("wrong").get_http_authorization().to_owned();
    for text in reasons.into_iter().chain([format!("{handler:?}")]) {
        assert!(!text.contains(secret.as_str()) && !text.contains("wrong"), "{text}");
    }
}

#[test]
fn a_completed_token_is_sent_by_later_connections_without_a_call() {
    let calls = Calls::new();
    let handler = handler(&calls, None, |request| request.complete(&token(PASSWORD)).unwrap());
    let first_port = free_port();
    let first_server = Server::start(first_port);
    let first = Client::new();
    first.connect(&handler, first_port).unwrap();
    assert!(data_flows(&first_server, &first, TIMEOUT));

    // The server keeps one session per token, so the next connection goes to another server.
    let second_port = free_port();
    let second_server = Server::start(second_port);
    let second = Client::new();
    second.connect(&handler, second_port).unwrap();
    assert!(data_flows(&second_server, &second, TIMEOUT));
    assert_eq!(calls.count(), 1);
}

#[test]
fn a_cleared_token_is_not_sent_and_the_closure_is_called() {
    let port = free_port();
    let calls = Calls::new();
    let handler = handler(&calls, Some(&token("wrong")), |request| {
        request.complete(&token(PASSWORD)).unwrap()
    });
    handler.set_token(None).unwrap();
    let server = Server::start(port);
    let client = Client::new();

    client.connect(&handler, port).unwrap();
    assert!(data_flows(&server, &client, TIMEOUT));
    assert_eq!(calls.count(), 1);
    // The server asked for a login rather than rejecting the cleared token.
    assert!(calls.reason(0).starts_with("LOGIN"), "{}", calls.reason(0));
}

#[test]
fn a_dropped_request_fails_the_login_until_a_token_and_a_reconnect() {
    let port = free_port();
    let calls = Calls::new();
    let handler = handler(&calls, None, drop);
    let server = Server::start(port);
    let client = Client::new();

    client.connect(&handler, port).unwrap();
    assert!(!data_flows(&server, &client, Duration::from_secs(2)));
    assert_eq!(calls.count(), 1);

    handler.set_token(Some(&token(PASSWORD))).unwrap();
    client.endpoint.reconnect().unwrap();
    assert!(data_flows(&server, &client, TIMEOUT));
    assert_eq!(calls.count(), 1);
}

#[test]
fn a_failed_or_panicking_answer_fails_the_login() {
    for panics in [false, true] {
        let port = free_port();
        let calls = Calls::new();
        let handler = handler(&calls, None, move |request| {
            if panics {
                panic!("no token in this test");
            }
            request.fail("no token in this test").unwrap();
        });
        let server = Server::start(port);
        let client = Client::new();

        client.connect(&handler, port).unwrap();
        assert!(
            !data_flows(&server, &client, Duration::from_secs(2)),
            "panics: {panics}"
        );
        assert_eq!(calls.count(), 1, "panics: {panics}");
    }
}

#[test]
fn a_dropped_handler_fails_its_pending_request_and_drops_its_closure() {
    struct Flag(Arc<AtomicBool>);
    impl Drop for Flag {
        fn drop(&mut self) {
            self.0.store(true, Ordering::SeqCst);
        }
    }

    let port = free_port();
    let dropped = Arc::new(AtomicBool::new(false));
    let flag = Flag(Arc::clone(&dropped));
    let (sender, requests) = mpsc::channel();
    let handler = LoginHandler::new(None, move |request, _| {
        let _keep = &flag;
        let _ = sender.send(request);
    })
    .unwrap();
    let server = Server::start(port);
    let client = Client::new();

    client.connect(&handler, port).unwrap();
    let request = requests.recv_timeout(TIMEOUT).unwrap();
    let address = handler.address("localhost:1");
    drop(handler);
    assert!(dropped.load(Ordering::SeqCst));
    // The release failed the request, so a later answer does not log the connection in.
    request.complete(&token(PASSWORD)).unwrap();
    assert!(!data_flows(&server, &client, Duration::from_secs(2)));

    // The name is free: an address that names it fails to connect.
    let other = DXEndpoint::create().unwrap();
    let error = other.connect(&address).unwrap_err().to_string();
    assert!(error.contains("rust-"), "{error}");
    other.close().unwrap();
}

#[test]
fn a_connection_of_a_dropped_handler_works_until_it_connects_again() {
    let port = free_port();
    let calls = Calls::new();
    let handler = handler(&calls, Some(&token(PASSWORD)), drop);
    let server = Server::start(port);
    let client = Client::new();
    client.connect(&handler, port).unwrap();
    assert!(data_flows(&server, &client, TIMEOUT));

    drop(handler);
    // The authorized connection goes on.
    assert!(data_flows(&server, &client, TIMEOUT));

    // A new server on the same port: the connection reconnects to it without a token, and the login request of the
    // server fails without a handler.
    drop(server);
    let server = Server::start(port);
    assert!(!data_flows(&server, &client, Duration::from_secs(3)));
    assert_eq!(calls.count(), 0);
}

#[test]
fn a_token_set_before_the_connect_is_sent_without_a_call() {
    let port = free_port();
    let calls = Calls::new();
    let handler = handler(&calls, None, drop);
    handler.set_token(Some(&token(PASSWORD))).unwrap();
    let server = Server::start(port);
    let client = Client::new();

    client.connect(&handler, port).unwrap();
    assert!(data_flows(&server, &client, TIMEOUT));
    assert_eq!(calls.count(), 0);
}

#[test]
fn handlers_have_unique_names_that_their_addresses_select() {
    let first = LoginHandler::new(None, |_, _| {}).unwrap();
    let second = LoginHandler::new(None, |_, _| {}).unwrap();
    assert_ne!(first.name(), second.name());
    assert!(first.name().starts_with("rust-"), "{}", first.name());
    assert_eq!(
        first.address("localhost:7400"),
        format!("localhost:7400[login=callback:{}]", first.name())
    );
    assert_eq!(
        format!("{first:?}"),
        format!("LoginHandler {{ name: {:?}, .. }}", first.name())
    );
}
