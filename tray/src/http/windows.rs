//! WinHTTP.

use super::NETWORK_TIMEOUT;
use crate::keys::secret::{zero_wide, Secret};
use crate::package::USER_AGENT;
use crate::win::wide;
use std::ffi::c_void;
use std::io;
use std::mem::{size_of, size_of_val};
use std::ptr::{null, null_mut};
use std::time::Duration;
use windows_sys::Win32::Networking::WinHttp::*;

const NETWORK_TIMEOUT_MS: i32 = NETWORK_TIMEOUT.as_millis() as i32;

struct HttpHandle(*mut c_void);

impl HttpHandle {
    fn new(handle: *mut c_void) -> io::Result<Self> {
        if handle.is_null() {
            Err(io::Error::last_os_error())
        } else {
            Ok(Self(handle))
        }
    }
}

impl Drop for HttpHandle {
    fn drop(&mut self) {
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}

/// Request headers, zeroed on drop because they can carry the key.
struct Headers(Vec<u16>);

impl Headers {
    fn new(accept: &str, bearer: Option<&Secret>) -> Self {
        // Reserve once so appending the key never reallocates and leaves a copy behind.
        let capacity = 128 + bearer.map_or(0, |secret| secret.expose().len());
        let mut headers = Self(Vec::with_capacity(capacity));
        headers
            .0
            .extend(format!("Accept: {accept}\r\n").encode_utf16());
        if let Some(secret) = bearer {
            headers.0.extend("Authorization: Bearer ".encode_utf16());
            headers.0.extend(secret.expose().encode_utf16());
            headers.0.extend("\r\n".encode_utf16());
        }
        headers.0.push(0);
        headers
    }
}

impl Drop for Headers {
    fn drop(&mut self) {
        zero_wide(&mut self.0);
    }
}

fn winhttp(result: i32) -> io::Result<()> {
    if result == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

/// An answered request. The handles close in reverse order of opening.
pub(super) struct Exchange {
    request: HttpHandle,
    _connection: HttpHandle,
    _session: HttpHandle,
    pub(super) status: u32,
}

impl Exchange {
    pub(super) fn send(
        host: &str,
        path: &str,
        accept: &str,
        bearer: Option<&Secret>,
        patience: Duration,
    ) -> io::Result<Self> {
        let headers = Headers::new(accept, bearer);
        let receive_ms = patience.as_millis() as i32;
        unsafe {
            let agent = wide(USER_AGENT);
            let session = HttpHandle::new(WinHttpOpen(
                agent.as_ptr(),
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                null(),
                null(),
                0,
            ))?;
            winhttp(WinHttpSetTimeouts(
                session.0,
                NETWORK_TIMEOUT_MS,
                NETWORK_TIMEOUT_MS,
                NETWORK_TIMEOUT_MS,
                receive_ms,
            ))?;
            let connection =
                HttpHandle::new(WinHttpConnect(session.0, wide(host).as_ptr(), 443, 0))?;
            let request = HttpHandle::new(WinHttpOpenRequest(
                connection.0,
                wide("GET").as_ptr(),
                wide(path).as_ptr(),
                null(),
                null(),
                null(),
                WINHTTP_FLAG_SECURE,
            ))?;
            let disabled = WINHTTP_DISABLE_COOKIES
                | WINHTTP_DISABLE_AUTHENTICATION
                | WINHTTP_DISABLE_REDIRECTS;
            winhttp(WinHttpSetOption(
                request.0,
                WINHTTP_OPTION_DISABLE_FEATURE,
                (&raw const disabled).cast(),
                size_of::<u32>() as u32,
            ))?;
            winhttp(WinHttpSendRequest(
                request.0,
                headers.0.as_ptr(),
                headers.0.len() as u32 - 1,
                null(),
                0,
                0,
                0,
            ))?;
            drop(headers);
            winhttp(WinHttpReceiveResponse(request.0, null_mut()))?;
            let mut status: u32 = 0;
            let mut size = size_of::<u32>() as u32;
            winhttp(WinHttpQueryHeaders(
                request.0,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                null(),
                (&raw mut status).cast(),
                &mut size,
                null_mut(),
            ))?;
            Ok(Self {
                request,
                _connection: connection,
                _session: session,
                status,
            })
        }
    }

    pub(super) fn location(&self) -> Option<String> {
        let mut text = [0u16; 4096];
        let mut size = size_of_val(&text) as u32;
        let read = unsafe {
            WinHttpQueryHeaders(
                self.request.0,
                WINHTTP_QUERY_LOCATION,
                null(),
                text.as_mut_ptr().cast(),
                &mut size,
                null_mut(),
            )
        };
        (read != 0).then(|| String::from_utf16_lossy(&text[..size as usize / 2]))
    }

    /// Hands the body to `sink` in pieces, and stops at the first error `sink` returns.
    pub(super) fn read(&mut self, sink: &mut dyn FnMut(&[u8]) -> io::Result<()>) -> io::Result<()> {
        let mut chunk = [0; 8192];
        loop {
            let mut size = 0;
            winhttp(unsafe {
                WinHttpReadData(
                    self.request.0,
                    chunk.as_mut_ptr().cast(),
                    chunk.len() as u32,
                    &mut size,
                )
            })?;
            if size == 0 {
                return Ok(());
            }
            sink(&chunk[..size as usize])?;
        }
    }
}
