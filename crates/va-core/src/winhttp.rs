//! HTTPS transport for direct provider endpoints, Windows only.
//!
//! The desktop's direct-endpoint path historically spoke plain HTTP over a
//! raw `TcpStream`, which cannot serve `https://` provider base URLs. This
//! module adds TLS without any new dependency: on Windows it calls the
//! operating system's own WinHTTP stack (winhttp.dll) through raw FFI —
//! the same hand-declared `extern "system"` pattern the desktop overlay
//! uses for Win32. WinHTTP performs the TLS handshake and certificate
//! validation itself; any failure surfaces as `Err` and the caller fails
//! closed (never a silent downgrade to plain HTTP).
//!
//! On other platforms `request` always errors: the desktop ships for
//! Windows, and non-Windows builds keep the fail-closed behaviour.

use std::collections::BTreeMap;

/// One completed HTTPS exchange: status code, response headers (keys
/// lower-cased, mirroring the plain-HTTP client), and the decoded body.
pub struct HttpsResponse {
    pub status: u16,
    pub headers: BTreeMap<String, String>,
    pub body: String,
}

/// Perform one HTTPS request. `headers` are sent verbatim, in order.
#[cfg(windows)]
pub fn request(
    method: &str,
    host: &str,
    port: u16,
    path: &str,
    headers: &[(String, String)],
    body: &str,
    timeout_ms: u64,
) -> Result<HttpsResponse, String> {
    imp::request(method, host, port, path, headers, body, timeout_ms)
}

/// Non-Windows builds have no in-tree TLS stack: fail closed.
#[cfg(not(windows))]
pub fn request(
    _method: &str,
    _host: &str,
    _port: u16,
    _path: &str,
    _headers: &[(String, String)],
    _body: &str,
    _timeout_ms: u64,
) -> Result<HttpsResponse, String> {
    Err("HTTPS direct endpoints are only supported on Windows builds".to_string())
}

#[cfg(windows)]
mod imp {
    use super::HttpsResponse;
    use std::collections::BTreeMap;
    use std::ffi::c_void;
    use std::ptr;

    type HInternet = *mut c_void;

    const WINHTTP_ACCESS_TYPE_DEFAULT_PROXY: u32 = 0;
    const WINHTTP_FLAG_SECURE: u32 = 0x0080_0000;
    const WINHTTP_ADD_REQUEST_FLAG_ADD: u32 = 0x2000_0000;
    const WINHTTP_QUERY_STATUS_CODE: u32 = 19;
    const WINHTTP_QUERY_RAW_HEADERS_CRLF: u32 = 21;
    const WINHTTP_QUERY_FLAG_NUMBER: u32 = 0x2000_0000;
    const ERROR_INSUFFICIENT_BUFFER: u32 = 122;

    #[link(name = "winhttp")]
    extern "system" {
        fn WinHttpOpen(
            psz_agent_w: *const u16,
            dw_access_type: u32,
            psz_proxy_w: *const u16,
            psz_proxy_bypass_w: *const u16,
            dw_flags: u32,
        ) -> HInternet;
        fn WinHttpSetTimeouts(
            h_internet: HInternet,
            dw_resolve_timeout: i32,
            dw_connect_timeout: i32,
            dw_send_timeout: i32,
            dw_receive_timeout: i32,
        ) -> i32;
        fn WinHttpConnect(
            h_session: HInternet,
            pswz_server_name: *const u16,
            n_server_port: u16,
            dw_reserved: u32,
        ) -> HInternet;
        fn WinHttpOpenRequest(
            h_connect: HInternet,
            pwsz_verb: *const u16,
            pwsz_object_name: *const u16,
            pwsz_version: *const u16,
            pwsz_referrer: *const u16,
            ppwsz_accept_types: *const *const u16,
            dw_flags: u32,
        ) -> HInternet;
        fn WinHttpAddRequestHeaders(
            h_request: HInternet,
            pwsz_headers: *const u16,
            dw_headers_length: u32,
            dw_modifiers: u32,
        ) -> i32;
        fn WinHttpSendRequest(
            h_request: HInternet,
            pwsz_headers: *const u16,
            dw_headers_length: u32,
            lp_optional: *const u8,
            dw_optional_length: u32,
            dw_total_length: u32,
            dw_context: usize,
        ) -> i32;
        fn WinHttpReceiveResponse(h_request: HInternet, lp_reserved: *mut c_void) -> i32;
        fn WinHttpQueryHeaders(
            h_request_info: HInternet,
            dw_info_level: u32,
            pwsz_name: *const u16,
            lp_buffer: *mut c_void,
            lpdw_buffer_length: *mut u32,
            lpdw_index: *mut u32,
        ) -> i32;
        fn WinHttpQueryDataAvailable(
            h_request: HInternet,
            lpdw_number_of_bytes_available: *mut u32,
        ) -> i32;
        fn WinHttpReadData(
            h_request: HInternet,
            lp_buffer: *mut u8,
            dw_number_of_bytes_to_read: u32,
            lpdw_number_of_bytes_read: *mut u32,
        ) -> i32;
        fn WinHttpCloseHandle(h_internet: HInternet) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetLastError() -> u32;
    }

    /// RAII wrapper: every WinHTTP handle closes exactly once.
    struct Handle(HInternet);

    impl Drop for Handle {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe { WinHttpCloseHandle(self.0) };
            }
        }
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn step(ok: bool, what: &str) -> Result<(), String> {
        if ok {
            Ok(())
        } else {
            Err(format!("winhttp {what} failed (os error {})", unsafe {
                GetLastError()
            }))
        }
    }

    pub fn request(
        method: &str,
        host: &str,
        port: u16,
        path: &str,
        headers: &[(String, String)],
        body: &str,
        timeout_ms: u64,
    ) -> Result<HttpsResponse, String> {
        let timeout = i32::try_from(timeout_ms).unwrap_or(i32::MAX);
        unsafe {
            let agent = wide("vibe-assembly/2.0 (va-core https client)");
            let session = Handle(WinHttpOpen(
                agent.as_ptr(),
                WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
                ptr::null(),
                ptr::null(),
                0,
            ));
            step(!session.0.is_null(), "open session")?;
            step(
                WinHttpSetTimeouts(session.0, timeout, timeout, timeout, timeout) != 0,
                "set timeouts",
            )?;

            let host_w = wide(host);
            let connect = Handle(WinHttpConnect(session.0, host_w.as_ptr(), port, 0));
            step(!connect.0.is_null(), "connect")?;

            let verb = wide(method);
            let object = wide(path);
            let request_handle = Handle(WinHttpOpenRequest(
                connect.0,
                verb.as_ptr(),
                object.as_ptr(),
                ptr::null(),
                ptr::null(),
                ptr::null(),
                WINHTTP_FLAG_SECURE,
            ));
            step(!request_handle.0.is_null(), "open request")?;

            if !headers.is_empty() {
                let mut block = String::new();
                for (name, value) in headers {
                    block.push_str(name);
                    block.push_str(": ");
                    block.push_str(value);
                    block.push_str("\r\n");
                }
                let block_w = wide(&block);
                // A length of -1 tells WinHTTP the string is NUL-terminated.
                step(
                    WinHttpAddRequestHeaders(
                        request_handle.0,
                        block_w.as_ptr(),
                        u32::MAX,
                        WINHTTP_ADD_REQUEST_FLAG_ADD,
                    ) != 0,
                    "add headers",
                )?;
            }

            let body_bytes = body.as_bytes();
            step(
                WinHttpSendRequest(
                    request_handle.0,
                    ptr::null(),
                    0,
                    body_bytes.as_ptr(),
                    body_bytes.len() as u32,
                    body_bytes.len() as u32,
                    0,
                ) != 0,
                "send request",
            )?;
            step(
                WinHttpReceiveResponse(request_handle.0, ptr::null_mut()) != 0,
                "receive response",
            )?;

            let mut status: u32 = 0;
            let mut status_len = std::mem::size_of::<u32>() as u32;
            step(
                WinHttpQueryHeaders(
                    request_handle.0,
                    WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                    ptr::null(),
                    &mut status as *mut u32 as *mut c_void,
                    &mut status_len,
                    ptr::null_mut(),
                ) != 0,
                "query status",
            )?;

            let response_headers = query_raw_headers(request_handle.0)?;

            // WinHTTP already de-chunked and decoded the transfer encoding;
            // drain the body through the availability loop.
            let mut bytes: Vec<u8> = Vec::new();
            loop {
                let mut available: u32 = 0;
                step(
                    WinHttpQueryDataAvailable(request_handle.0, &mut available) != 0,
                    "query data",
                )?;
                if available == 0 {
                    break;
                }
                let mut chunk = vec![0u8; available as usize];
                let mut read: u32 = 0;
                step(
                    WinHttpReadData(request_handle.0, chunk.as_mut_ptr(), available, &mut read)
                        != 0,
                    "read data",
                )?;
                if read == 0 {
                    break;
                }
                chunk.truncate(read as usize);
                bytes.extend_from_slice(&chunk);
            }

            Ok(HttpsResponse {
                status: status as u16,
                headers: response_headers,
                body: String::from_utf8_lossy(&bytes).into_owned(),
            })
        }
    }

    /// Response headers as a lower-cased map, parsed from WinHTTP's raw
    /// CRLF block (whose first line is the status line, skipped here) —
    /// the same shape the plain-HTTP client produces.
    fn query_raw_headers(request: HInternet) -> Result<BTreeMap<String, String>, String> {
        unsafe {
            let mut length: u32 = 0;
            let first = WinHttpQueryHeaders(
                request,
                WINHTTP_QUERY_RAW_HEADERS_CRLF,
                ptr::null(),
                ptr::null_mut(),
                &mut length,
                ptr::null_mut(),
            );
            if first != 0 || GetLastError() != ERROR_INSUFFICIENT_BUFFER {
                return Err(format!(
                    "winhttp query headers failed (os error {})",
                    GetLastError()
                ));
            }
            // The reported length is in bytes, including the final NUL.
            let mut units = vec![0u16; (length as usize / 2).max(1)];
            step(
                WinHttpQueryHeaders(
                    request,
                    WINHTTP_QUERY_RAW_HEADERS_CRLF,
                    ptr::null(),
                    units.as_mut_ptr() as *mut c_void,
                    &mut length,
                    ptr::null_mut(),
                ) != 0,
                "query headers",
            )?;
            let text = String::from_utf16_lossy(&units);
            let mut headers = BTreeMap::new();
            for line in text.trim_end_matches('\0').lines().skip(1) {
                if let Some((name, value)) = line.split_once(':') {
                    headers.insert(name.trim().to_lowercase(), value.trim().to_string());
                }
            }
            Ok(headers)
        }
    }
}
