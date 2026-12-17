//! Logins, passwords and tokens given in an address, a property or a token reach no error text, report of
//! `ErrorManager` or `Display` output. The connector addresses and errors are checked in `connectors.rs`, the log
//! records in `logging.rs`.

use dxfeed_graal::history::HistoryEndpoint;
use dxfeed_graal::{AuthToken, DXEndpoint, Error, ErrorManager, Role};

const SECRET: &str = "rustsecret";

#[test]
fn an_auth_token_displays_its_scheme_only() {
    let basic = AuthToken::create_basic_token("rustuser", SECRET).unwrap();
    assert_eq!(basic.to_string(), "Basic ****");
    let bearer = AuthToken::create_bearer_token(SECRET).unwrap();
    assert_eq!(bearer.to_string(), "Bearer ****");
    assert_eq!(format!("{bearer:?}"), r#"AuthToken { scheme: "Bearer", .. }"#);
    assert_eq!(bearer.get_value(), SECRET, "the getters give the value");
}

// One test, since ErrorManager is global.
#[test]
fn java_exceptions_and_reports_hide_the_secrets() {
    let endpoint = DXEndpoint::create_with_role(Role::Feed).unwrap();
    // An unclosed bracket: the SDK puts the address into the message of the exception.
    let error = endpoint
        .connect(&format!("127.0.0.1:1[password={SECRET},login=entitle:{SECRET}"))
        .unwrap_err();
    let Error::Java(java) = &error else {
        panic!("expected a Java exception, got {error:?}");
    };
    assert!(java.get_message().contains("password=***"), "{java}");
    for text in [
        error.to_string(),
        format!("{error:?}"),
        java.get_message().to_owned(),
        java.get_stack_trace().to_owned(),
    ] {
        assert!(!text.contains(SECRET), "{text}");
    }

    ErrorManager::set_handler(|_| {});
    ErrorManager::report_error("Test", &error);
    ErrorManager::report(
        "Test",
        format!("connect to rustuser:{SECRET}@host:7300[token={SECRET}]"),
    );
    let errors = ErrorManager::get_errors();
    ErrorManager::reset_handler();
    let [.., java_report, report] = &errors[..] else {
        panic!("no reports: {errors:?}");
    };
    assert_eq!(report.message, "connect to ***@host:7300[token=***]");
    for info in [java_report, report] {
        let text = format!("{info} {info:?}");
        assert!(!text.contains(SECRET), "{text}");
    }
}

#[test]
fn a_history_endpoint_builder_hides_the_user_information() {
    let builder = HistoryEndpoint::new_builder()
        .with_address(format!("https://rustuser:{SECRET}@host/candles"))
        .with_password(SECRET);
    let text = format!("{builder:?}");
    assert!(text.contains("https://***@host/candles"), "{text}");
    assert!(!text.contains(SECRET), "{text}");
}
