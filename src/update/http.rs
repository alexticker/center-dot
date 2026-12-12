//! Bounded WinHTTP requests through the Windows proxy and trust store.
use super::Error;
use std::{ffi::c_void, ptr};
use windows::Win32::Networking::WinHttp::*;
use windows_core::{HSTRING, PCWSTR, w};

struct Handle(*mut c_void);
impl Handle {
    fn new(raw: *mut c_void) -> Result<Self, Error> {
        if raw.is_null() {
            Err(Error::Network)
        } else {
            Ok(Self(raw))
        }
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}

impl From<windows_core::Error> for Error {
    fn from(_: windows_core::Error) -> Self {
        Self::Network
    }
}

pub(super) fn get(
    host: PCWSTR,
    path: &str,
    limit: usize,
    mut progress: impl FnMut(usize),
) -> Result<Vec<u8>, Error> {
    let ua = HSTRING::from(concat!("CenterDot/", env!("CARGO_PKG_VERSION")));
    let path = HSTRING::from(path);
    unsafe {
        let session = Handle::new(WinHttpOpen(
            &ua,
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        ))?;
        WinHttpSetTimeouts(session.0, 8000, 10000, 10000, 20000)?;
        let conn = Handle::new(WinHttpConnect(
            session.0,
            host,
            INTERNET_DEFAULT_HTTPS_PORT,
            0,
        ))?;
        let req = Handle::new(WinHttpOpenRequest(
            conn.0,
            w!("GET"),
            &path,
            PCWSTR::null(),
            PCWSTR::null(),
            ptr::null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        WinHttpSendRequest(req.0, None, None, 0, 0, 0)?;
        WinHttpReceiveResponse(req.0, ptr::null_mut())?;
        let mut code = 0u32;
        let mut size = 4;
        WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&mut code as *mut u32).cast()),
            &mut size,
            ptr::null_mut(),
        )?;
        match code {
            200 => (),
            403 | 429 => return Err(Error::RateLimit),
            404 => return Err(Error::Missing),
            _ => return Err(Error::Network),
        }
        let mut buf = Vec::new();
        let mut chunk = [0u8; 32768];
        loop {
            let mut read = 0;
            WinHttpReadData(
                req.0,
                chunk.as_mut_ptr().cast(),
                chunk.len() as u32,
                &mut read,
            )?;
            if read == 0 {
                break;
            }
            if buf.len() + read as usize > limit {
                return Err(Error::Invalid);
            }
            buf.extend_from_slice(&chunk[..read as usize]);
            progress(buf.len());
        }
        Ok(buf)
    }
}
