//! The reader of instrument profiles from files and URLs.

use std::ffi::{CStr, CString};
use std::ptr;
use std::time::Duration;

use dxfeed_graal_sys as sys;

use crate::AuthToken;
use crate::error::{Error, JavaException, Result, c_string};
use crate::handle::{Handle, sdk_list};
use crate::ipf::profile::take_string;
use crate::ipf::profile_handle::take_handles;
use crate::ipf::{InstrumentProfile, InstrumentProfileHandle};
use crate::isolate::call;
use crate::request::{RequestFuture, timeout_millis};
use crate::system;

/// Reads instrument profiles in the Instrument Profile Format from files and URLs (`InstrumentProfileReader`).
///
/// The address is a file path, a URL such as `https://tools.dxfeed.com/ipf` or `<host>:<port>`; zip and gzip data
/// is unpacked. Credentials can be a part of the URL, `https://user:password@host/path`, or are given to
/// [`read_from_file_with_credentials`](Self::read_from_file_with_credentials) or
/// [`read_from_file_with_token`](Self::read_from_file_with_token). [`read_from_bytes`](Self::read_from_bytes) reads
/// data that is already in memory.
///
/// Each read copies the profiles into [`InstrumentProfile`] values; its `_as_handles` variant keeps them in the SDK
/// and gives [`InstrumentProfileHandle`]s, which is several times faster on large files.
///
/// The reads of an address that copy the profiles have `_async` variants, which return futures ([`RequestFuture`]):
/// dropping the future cancels the read, and [`with_async_timeouts`](Self::with_async_timeouts) sets its timeouts. The
/// blocking reads cannot be cancelled and have the timeouts of QD: 30 seconds for a connect and 60 seconds for each
/// read, or the values of the system properties `com.devexperts.io.URLInputStream.connectTimeout` and
/// `com.devexperts.io.URLInputStream.readTimeout` in milliseconds. Set the properties before the first such read of the
/// process: a later change has no effect on the blocking reads.
///
/// As in Java, a reader keeps the last modification time and the completeness of its last blocking read: reads on
/// several threads at once report those of either, so give each thread a reader of its own. An async read reports
/// neither.
///
/// ```no_run
/// use dxfeed_graal::ipf::InstrumentProfileReader;
///
/// let profiles = InstrumentProfileReader::new()?.read_from_file("profiles.ipf.zip")?;
/// for profile in &profiles {
///     println!("{profile}");
/// }
/// # Ok::<(), dxfeed_graal::Error>(())
/// ```
pub struct InstrumentProfileReader {
    handle: Handle<sys::dxfg_v4_instrument_profile_reader_t>,
    /// The connect and the read timeout of the async reads; `None` for the ones of QD.
    async_timeouts: Option<(Duration, Duration)>,
}

impl InstrumentProfileReader {
    /// Creates a reader.
    pub fn new() -> Result<Self> {
        // SAFETY: the out-pointer is valid for writes.
        let handle = Handle::create(|t, out| unsafe { sys::dxfg_v4_InstrumentProfileReader_new(t, out) })?;
        Ok(InstrumentProfileReader {
            handle,
            async_timeouts: None,
        })
    }

    /// Sets the timeouts of the `_async` reads: `connect` for establishing each connection, and `read` for each read of
    /// the response, after which a read fails when the server has sent nothing; the whole duration is not limited. They
    /// are rounded up to whole milliseconds, and zero means no timeout.
    ///
    /// The default is 30 and 60 seconds, or the values that the system properties
    /// `com.devexperts.io.URLInputStream.connectTimeout` and `com.devexperts.io.URLInputStream.readTimeout` have when
    /// the read starts. The blocking reads keep their timeouts.
    ///
    /// ```no_run
    /// use std::time::Duration;
    ///
    /// use dxfeed_graal::Result;
    /// use dxfeed_graal::ipf::{InstrumentProfile, InstrumentProfileReader};
    ///
    /// async fn profiles(address: &str) -> Result<Vec<InstrumentProfile>> {
    ///     let reader =
    ///         InstrumentProfileReader::new()?.with_async_timeouts(Duration::from_secs(5), Duration::from_secs(20));
    ///     reader.read_from_file_async(address).await
    /// }
    /// ```
    #[must_use]
    pub fn with_async_timeouts(mut self, connect: Duration, read: Duration) -> Self {
        self.async_timeouts = Some((connect, read));
        self
    }

    /// The URL that an address stands for: `<host>:<port>` gives `http://<host>:<port>/ipf/all.ipf.gz`, file paths
    /// and URLs stay as they are (`resolveSourceURL`).
    #[doc(alias = "resolveSourceURL")]
    pub fn resolve_source_url(address: &str) -> Result<String> {
        let address = c_string(address, "the address")?;
        let mut url = ptr::null();
        // SAFETY: the address is live and the out-pointer is valid for writes.
        call(|t| unsafe { sys::dxfg_v4_InstrumentProfileReader_resolveSourceURL(t, address.as_ptr(), &mut url) })?;
        // SAFETY: the SDK wrote a NUL-terminated string or NULL, which is ours to release.
        Ok(unsafe { take_string(url) })
    }

    /// The last modification time of the last file read, in milliseconds since the Unix epoch, or `0` if it is not
    /// known (`getLastModified`).
    #[doc(alias = "getLastModified")]
    pub fn get_last_modified(&self) -> Result<i64> {
        let mut time = 0;
        let r = self.handle.as_ptr();
        // SAFETY: the reader is live and the out-pointer is valid for writes.
        call(|t| unsafe { sys::dxfg_v4_InstrumentProfileReader_getLastModified(t, r, &mut time) })?;
        Ok(time)
    }

    /// Whether the last file read was complete: its data ended with the end-of-file mark of the format
    /// (`wasComplete`).
    #[doc(alias = "wasComplete")]
    pub fn was_complete(&self) -> Result<bool> {
        let mut complete = 0;
        let r = self.handle.as_ptr();
        // SAFETY: the reader is live and the out-pointer is valid for writes.
        call(|t| unsafe { sys::dxfg_v4_InstrumentProfileReader_wasComplete(t, r, &mut complete) })?;
        Ok(complete != 0)
    }

    /// Reads the profiles from an address (`readFromFile`).
    ///
    /// Returns an error if the data does not conform to the format or cannot be read.
    #[doc(alias = "readFromFile")]
    pub fn read_from_file(&self, address: &str) -> Result<Vec<InstrumentProfile>> {
        let address = c_string(address, "the address")?;
        let r = self.handle.as_ptr();
        self.read(|t, out| {
            // SAFETY: the reader and the address are live; the out-pointer is valid for writes.
            unsafe { sys::dxfg_v4_InstrumentProfileReader_readFromFile(t, r, address.as_ptr(), out) }
        })
    }

    /// Reads the profiles from an address with the user and the password of basic authentication, which take
    /// precedence over those in the URL (`readFromFile`).
    #[doc(alias = "readFromFile")]
    pub fn read_from_file_with_credentials(
        &self,
        address: &str,
        user: &str,
        password: &str,
    ) -> Result<Vec<InstrumentProfile>> {
        let address = c_string(address, "the address")?;
        let user: CString = c_string(user, "the user")?;
        let password = c_string(password, "the password")?;
        let r = self.handle.as_ptr();
        self.read(|t, out| {
            // SAFETY: the reader and the strings are live; the out-pointer is valid for writes.
            unsafe {
                sys::dxfg_v4_InstrumentProfileReader_readFromFileWithUserAndPassword(
                    t,
                    r,
                    address.as_ptr(),
                    user.as_ptr(),
                    password.as_ptr(),
                    out,
                )
            }
        })
    }

    /// Reads the profiles from an address with an authorization token, which takes precedence over the credentials
    /// in the URL (`readFromFile(String, AuthToken)`).
    #[doc(alias = "readFromFile")]
    pub fn read_from_file_with_token(&self, address: &str, token: &AuthToken) -> Result<Vec<InstrumentProfile>> {
        let address = c_string(address, "the address")?;
        let token = token.to_sdk()?;
        let (r, token) = (self.handle.as_ptr(), token.as_ptr());
        self.read(|t, out| {
            // SAFETY: the reader, the address and the token are live; the out-pointer is valid for writes.
            unsafe { sys::dxfg_v4_InstrumentProfileReader_readFromFileWithToken(t, r, address.as_ptr(), token, out) }
        })
    }

    /// The future of the result of [`read_from_file`](Self::read_from_file). The read starts at once on a thread of the
    /// SDK, and dropping the future cancels it. It does not update [`get_last_modified`](Self::get_last_modified) and
    /// [`was_complete`](Self::was_complete).
    ///
    /// ```no_run
    /// use dxfeed_graal::Result;
    /// use dxfeed_graal::ipf::{InstrumentProfile, InstrumentProfileReader};
    ///
    /// async fn profiles(address: &str) -> Result<Vec<InstrumentProfile>> {
    ///     InstrumentProfileReader::new()?.read_from_file_async(address).await
    /// }
    /// ```
    pub fn read_from_file_async(&self, address: &str) -> RequestFuture<Vec<InstrumentProfile>> {
        self.read_async(address, |address, connect, read| {
            start_read(|t, out| {
                // SAFETY: the address is live and the out-pointer is valid for writes.
                unsafe {
                    sys::dxfg_v4_InstrumentProfileReader_readFromFilePromise(t, address.as_ptr(), connect, read, out)
                }
            })
        })
    }

    /// The future of the result of [`read_from_file_with_credentials`](Self::read_from_file_with_credentials); it works
    /// as [`read_from_file_async`](Self::read_from_file_async).
    pub fn read_from_file_with_credentials_async(
        &self,
        address: &str,
        user: &str,
        password: &str,
    ) -> RequestFuture<Vec<InstrumentProfile>> {
        self.read_async(address, |address, connect, read| {
            let (user, password) = (c_string(user, "the user")?, c_string(password, "the password")?);
            start_read(|t, out| {
                // SAFETY: the strings are live and the out-pointer is valid for writes.
                unsafe {
                    sys::dxfg_v4_InstrumentProfileReader_readFromFileWithUserAndPasswordPromise(
                        t,
                        address.as_ptr(),
                        user.as_ptr(),
                        password.as_ptr(),
                        connect,
                        read,
                        out,
                    )
                }
            })
        })
    }

    /// The future of the result of [`read_from_file_with_token`](Self::read_from_file_with_token); it works as
    /// [`read_from_file_async`](Self::read_from_file_async).
    pub fn read_from_file_with_token_async(
        &self,
        address: &str,
        token: &AuthToken,
    ) -> RequestFuture<Vec<InstrumentProfile>> {
        self.read_async(address, |address, connect, read| {
            let token = token.to_sdk()?;
            start_read(|t, out| {
                // SAFETY: the address and the token are live and the out-pointer is valid for writes.
                unsafe {
                    sys::dxfg_v4_InstrumentProfileReader_readFromFileWithTokenPromise(
                        t,
                        address.as_ptr(),
                        token.as_ptr(),
                        connect,
                        read,
                        out,
                    )
                }
            })
        })
    }

    /// Reads the profiles from data in memory, as a file at `address` would give them: zip and gzip data is
    /// unpacked; `address` only names the data in the warning about incomplete data (`read(InputStream, String)`).
    ///
    /// It updates [`was_complete`](Self::was_complete), not [`get_last_modified`](Self::get_last_modified).
    #[doc(alias = "read")]
    pub fn read_from_bytes(&self, bytes: &[u8], address: &str) -> Result<Vec<InstrumentProfile>> {
        let address = c_string(address, "the address")?;
        let stream = byte_stream(bytes)?;
        let (r, stream) = (self.handle.as_ptr(), stream.as_ptr());
        self.read(|t, out| {
            // SAFETY: the reader, the stream and the address are live; the out-pointer is valid for writes.
            unsafe { sys::dxfg_v4_InstrumentProfileReader_readWithAddress(t, r, stream, address.as_ptr(), out) }
        })
    }

    /// Reads the profiles from an address, as [`read_from_file`](Self::read_from_file) does, and keeps them in the
    /// SDK: it gives their handles instead of copies (`readFromFile`).
    #[doc(alias = "readFromFile")]
    pub fn read_from_file_as_handles(&self, address: &str) -> Result<Vec<InstrumentProfileHandle>> {
        let address = c_string(address, "the address")?;
        let r = self.handle.as_ptr();
        read_handles(|t, out| {
            // SAFETY: the reader and the address are live; the out-pointer is valid for writes.
            unsafe { sys::dxfg_v4_InstrumentProfileReader_readFromFileAsHandles(t, r, address.as_ptr(), out) }
        })
    }

    /// Reads the profiles as [`read_from_file_with_credentials`](Self::read_from_file_with_credentials) does and
    /// gives their handles (`readFromFile`).
    #[doc(alias = "readFromFile")]
    pub fn read_from_file_with_credentials_as_handles(
        &self,
        address: &str,
        user: &str,
        password: &str,
    ) -> Result<Vec<InstrumentProfileHandle>> {
        let address = c_string(address, "the address")?;
        let user = c_string(user, "the user")?;
        let password = c_string(password, "the password")?;
        let r = self.handle.as_ptr();
        read_handles(|t, out| {
            // SAFETY: the reader and the strings are live; the out-pointer is valid for writes.
            unsafe {
                sys::dxfg_v4_InstrumentProfileReader_readFromFileWithUserAndPasswordAsHandles(
                    t,
                    r,
                    address.as_ptr(),
                    user.as_ptr(),
                    password.as_ptr(),
                    out,
                )
            }
        })
    }

    /// Reads the profiles as [`read_from_file_with_token`](Self::read_from_file_with_token) does and gives their
    /// handles (`readFromFile(String, AuthToken)`).
    #[doc(alias = "readFromFile")]
    pub fn read_from_file_with_token_as_handles(
        &self,
        address: &str,
        token: &AuthToken,
    ) -> Result<Vec<InstrumentProfileHandle>> {
        let address = c_string(address, "the address")?;
        let token = token.to_sdk()?;
        let (r, token) = (self.handle.as_ptr(), token.as_ptr());
        read_handles(|t, out| {
            // SAFETY: the reader, the address and the token are live; the out-pointer is valid for writes.
            unsafe {
                sys::dxfg_v4_InstrumentProfileReader_readFromFileWithTokenAsHandles(t, r, address.as_ptr(), token, out)
            }
        })
    }

    /// Reads the profiles from data in memory as [`read_from_bytes`](Self::read_from_bytes) does and gives their
    /// handles (`read(InputStream, String)`).
    #[doc(alias = "read")]
    pub fn read_from_bytes_as_handles(&self, bytes: &[u8], address: &str) -> Result<Vec<InstrumentProfileHandle>> {
        let address = c_string(address, "the address")?;
        let stream = byte_stream(bytes)?;
        let (r, stream) = (self.handle.as_ptr(), stream.as_ptr());
        read_handles(|t, out| {
            // SAFETY: the reader, the stream and the address are live; the out-pointer is valid for writes.
            unsafe {
                sys::dxfg_v4_InstrumentProfileReader_readWithAddressAsHandles(t, r, stream, address.as_ptr(), out)
            }
        })
    }

    /// The future of a read that `start` starts with the address and the connect and the read timeout in milliseconds.
    fn read_async(
        &self,
        address: &str,
        start: impl FnOnce(&CStr, i32, i32) -> Result<Handle<sys::dxfg_v4_promise_t>>,
    ) -> RequestFuture<Vec<InstrumentProfile>> {
        RequestFuture::from_promise(
            || {
                let address = c_string(address, "the address")?;
                let (connect, read) = match self.async_timeouts {
                    Some((connect, read)) => (timeout_millis(connect), timeout_millis(read)),
                    None => (
                        default_timeout("com.devexperts.io.URLInputStream.connectTimeout", 30_000)?,
                        default_timeout("com.devexperts.io.URLInputStream.readTimeout", 60_000)?,
                    ),
                };
                start(&address, connect, read)
            },
            |promise| {
                let promise = promise.cast::<sys::dxfg_v4_promise_instrument_profiles_t>();
                // SAFETY: the promise of profiles is live and the out-pointer is valid for writes.
                read_handles(|t, out| unsafe {
                    sys::dxfg_v4_Promise_List_InstrumentProfile_getResult(t, promise, out)
                })?
                .iter()
                .map(InstrumentProfileHandle::to_profile)
                .collect()
            },
        )
    }

    fn read(
        &self,
        f: impl FnOnce(crate::isolate::Thread, *mut *mut sys::dxfg_v4_instrument_profile_data_list) -> i32,
    ) -> Result<Vec<InstrumentProfile>> {
        let mut list = ptr::null_mut();
        call(|t| f(t, &mut list))?;
        if list.is_null() {
            return Err(Error::Java(JavaException::null_result()));
        }
        // SAFETY: the SDK filled the list, which is released once after the copy.
        let profiles = unsafe { profiles(list) };
        // SAFETY: as above; nothing uses it afterwards.
        crate::error_manager::report_release(
            "InstrumentProfileReader",
            call(|t| unsafe { sys::dxfg_v4_instrument_profile_data_list_release(t, list) }),
        );
        profiles
    }
}

/// Calls a function of the SDK that starts a read and gives its promise.
fn start_read(
    f: impl FnOnce(crate::isolate::Thread, *mut *mut sys::dxfg_v4_promise_instrument_profiles_t) -> i32,
) -> Result<Handle<sys::dxfg_v4_promise_t>> {
    // A promise of profiles starts with its base, the promise.
    Handle::create(|t, out: *mut *mut sys::dxfg_v4_promise_t| f(t, out.cast()))
}

/// The default timeout of an async read in milliseconds: the current value of the system property `key` of QD, or
/// `default`.
fn default_timeout(key: &str, default: i32) -> Result<i32> {
    let value = system::get_property(key)?.and_then(|value| value.trim().parse().ok());
    Ok(value.filter(|&millis| millis >= 0).unwrap_or(default))
}

/// A Java input stream over a copy of `bytes`.
fn byte_stream(bytes: &[u8]) -> Result<Handle<sys::dxfg_v4_input_stream_t>> {
    let size = i32::try_from(bytes.len())
        .map_err(|_| Error::InvalidArgument(format!("{} bytes do not fit in a Java array", bytes.len())))?;
    Handle::create(|t, out| {
        // SAFETY: `bytes` has `size` bytes, which the SDK copies; the out-pointer is valid for writes.
        unsafe { sys::dxfg_v4_ByteArrayInputStream_new(t, bytes.as_ptr().cast(), size, out) }
    })
}

/// Calls a read function of the SDK that gives a list of handles, and takes them.
fn read_handles(
    f: impl FnOnce(crate::isolate::Thread, *mut *mut sys::dxfg_v4_instrument_profile_list) -> i32,
) -> Result<Vec<InstrumentProfileHandle>> {
    let mut list = ptr::null_mut();
    call(|t| f(t, &mut list))?;
    if list.is_null() {
        return Err(Error::Java(JavaException::null_result()));
    }
    // SAFETY: the SDK filled the list, which is ours with its handles.
    unsafe { take_handles("InstrumentProfileReader", list) }
}

/// Copies the profiles of an SDK list.
///
/// # Safety
///
/// `list` must point to a live list.
unsafe fn profiles(list: *const sys::dxfg_v4_instrument_profile_data_list) -> Result<Vec<InstrumentProfile>> {
    // SAFETY: the caller guarantees the list is live.
    let list = unsafe { &*list };
    // SAFETY: the list has `size` elements, each a live structure.
    unsafe { sdk_list(list.elements, list.size) }
        .iter()
        .map(|&data| unsafe { InstrumentProfile::from_sys(data) })
        .collect()
}

impl std::fmt::Debug for InstrumentProfileReader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("InstrumentProfileReader").finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_timeout_is_the_one_of_the_system_property() {
        let key = "dxfeed.graal.test.timeout";
        assert_eq!(default_timeout(key, 30_000).unwrap(), 30_000);
        for (value, expected) in [("1500", 1500), ("0", 0), ("-1", 30_000), ("soon", 30_000)] {
            system::set_property(key, value).unwrap();
            assert_eq!(default_timeout(key, 30_000).unwrap(), expected, "{value}");
        }
    }
}
