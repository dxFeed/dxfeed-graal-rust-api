//! The publisher of an endpoint.

use std::sync::{Arc, Mutex, OnceLock};

use dxfeed_graal_sys as sys;

use crate::endpoint::{DXEndpoint, EndpointState, Role};
use crate::error::Result;
use crate::event::{Event, EventKind, SysEvents};
use crate::handle::Handle;
use crate::isolate::call;
use crate::observable::ObservableSubscription;

/// The publisher of a [`DXEndpoint`](crate::DXEndpoint): publishes events to its subscribers (`DXPublisher`).
///
/// It keeps its endpoint open; cloning it is cheap.
#[derive(Clone)]
pub struct DXPublisher {
    state: Arc<EndpointState>,
}

impl DXPublisher {
    /// Returns the publisher of the default endpoint of the process with the [`Role::Publisher`] role,
    /// [`DXEndpoint::get_instance_with_role`] (`DXPublisher.getInstance()`).
    ///
    /// The endpoint is configured on first use by the system properties, such as `dxpublisher.address`, and the
    /// properties file that [`DXEndpoint::DXPUBLISHER_PROPERTIES_PROPERTY`] names; closing it closes it for the whole
    /// process.
    #[doc(alias = "getInstance")]
    pub fn get_instance() -> Result<&'static DXPublisher> {
        static INSTANCE: OnceLock<DXPublisher> = OnceLock::new();
        static INIT: Mutex<()> = Mutex::new(());
        crate::get_or_try_init(&INSTANCE, &INIT, || {
            Ok(DXEndpoint::get_instance_with_role(Role::Publisher)?.get_publisher())
        })
    }

    pub(crate) fn new(state: Arc<EndpointState>) -> Self {
        DXPublisher { state }
    }

    /// Publishes `events`. The endpoint's own feed receives them for the symbols it is subscribed to; a connected
    /// publisher endpoint also sends them to remote subscribers. Events without subscribers are dropped. If the
    /// endpoint is closed, the events are dropped silently and the call returns `Ok`, as in Java.
    ///
    /// Fails with [`Error::InvalidArgument`](crate::Error::InvalidArgument), publishing nothing, when a string holds a
    /// NUL byte or an exchange code does not fit a Java `char`; with [`Error::Java`](crate::Error::Java) when the SDK
    /// refuses the events. Java refuses an [`OrderBase`](crate::event::OrderBase) and an order with a negative index,
    /// with `SNAPSHOT_END` or `SNAPSHOT_SNIP` and a non-zero index, with an undefined side unless it is empty, or with
    /// a market maker over 8 characters; of a market maker of 5 to 8 characters it keeps the last 4.
    ///
    /// One call with many events is faster than many calls: see [Performance](crate#performance).
    ///
    /// # Examples
    ///
    /// Two quotes in one call. The endpoint is a local hub, whose own feed receives them; one with
    /// [`Role::Publisher`], connected to an address such as `:7700`, sends them to its subscribers:
    ///
    /// ```
    /// use std::sync::mpsc;
    /// use std::time::Duration;
    ///
    /// use dxfeed_graal::event::Quote;
    /// use dxfeed_graal::{DXEndpoint, Role};
    ///
    /// let endpoint = DXEndpoint::create_with_role(Role::LocalHub)?;
    /// let subscription = endpoint.get_feed().create_subscription::<Quote>()?;
    /// let (sender, receiver) = mpsc::channel();
    /// subscription.add_event_listener(move |quotes| {
    ///     for quote in quotes {
    ///         sender.send(quote.to_owned()).ok();
    ///     }
    /// })?;
    /// subscription.add_symbols(["AAPL", "IBM"])?;
    ///
    /// let mut apple = Quote::new("AAPL");
    /// apple.bid_price = 187.5;
    /// apple.ask_price = 187.6;
    /// let mut ibm = Quote::new("IBM");
    /// ibm.bid_price = 214.1;
    /// ibm.ask_price = 214.3;
    /// endpoint.get_publisher().publish_events(&[apple.into(), ibm.into()])?;
    ///
    /// for _ in 0..2 {
    ///     let quote = receiver.recv_timeout(Duration::from_secs(10)).expect("a quote");
    ///     println!("{}: {} / {}", quote.symbol, quote.bid_price, quote.ask_price);
    /// }
    /// endpoint.close_and_await_termination()?;
    /// # Ok::<(), dxfeed_graal::Error>(())
    /// ```
    #[doc(alias = "publishEvents")]
    pub fn publish_events(&self, events: &[Event]) -> Result<()> {
        let p = self.state.publisher.as_ptr();
        SysEvents::with(events, |sys_events| {
            let mut list = sys_events.list();
            // SAFETY: the publisher and the list are live; the SDK only reads the list and the events.
            call(|t| unsafe { sys::dxfg_v4_DXPublisher_publishEvents(t, p, &mut list) })
        })
    }

    /// The subscription of the publisher to the events of type `E`, such as [`Profile`](crate::event::Profile): its
    /// change listeners learn the symbols that the subscribers of the endpoint ask for (`getSubscription`).
    ///
    /// ```no_run
    /// # fn main() -> dxfeed_graal::Result<()> {
    /// use dxfeed_graal::event::Profile;
    /// use dxfeed_graal::{DXEndpoint, Role, Symbol};
    ///
    /// let endpoint = DXEndpoint::create_with_role(Role::Publisher)?;
    /// let subscription = endpoint.get_publisher().get_subscription::<Profile>()?;
    /// subscription.add_change_listener(|symbols: &[Symbol]| println!("subscribed to {symbols:?}"))?;
    /// endpoint.connect(":7700")?;
    /// # Ok(())
    /// # }
    /// ```
    #[doc(alias = "getSubscription")]
    pub fn get_subscription<E: EventKind>(&self) -> Result<ObservableSubscription> {
        let p = self.state.publisher.as_ptr();
        // SAFETY: the publisher is live and the out-pointer is valid for writes.
        let handle =
            Handle::create(|t, out| unsafe { sys::dxfg_v4_DXPublisher_getSubscription(t, p, E::TYPE.to_sys(), out) })?;
        Ok(ObservableSubscription::new(
            handle,
            self.state.publisher_listeners(E::TYPE),
            self.clone(),
        ))
    }
}

impl std::fmt::Debug for DXPublisher {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DXPublisher")
            .field("role", &self.state.role)
            .field("closed", &self.state.is_closed())
            .finish_non_exhaustive()
    }
}
