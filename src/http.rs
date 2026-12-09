use std::ffi::c_void;
use std::ptr::null_mut;

use windows::core::{Error, PCWSTR};
use windows::Win32::Foundation::GetLastError;
use windows::Win32::Networking::WinHttp::{
    WinHttpAddRequestHeaders, WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest,
    WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
    WinHttpSetOption, WinHttpSetTimeouts, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
    WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, WINHTTP_ADDREQ_FLAG_ADD, WINHTTP_ADDREQ_FLAG_REPLACE,
    WINHTTP_FLAG_SECURE, WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2, WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_3,
    WINHTTP_OPTION_SECURE_PROTOCOLS, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
};

use crate::usage::{parse_usage, Usage};

pub const PATHS: [&str; 2] = ["/inference/go/v1/usage", "/zen/go/v1/usage"];

const HOST: &str = "opencode.ai";
const PORT: u16 = 443;
const MAX_BODY_BYTES: usize = 64 * 1024;
const READ_CHUNK: usize = 8 * 1024;

#[derive(Debug, Clone)]
pub struct FetchError {
    pub message: String,
    pub auth: bool,
    pub status: Option<u16>,
}

#[derive(Debug, Clone)]
pub struct FetchSuccess {
    pub usage: Usage,
    pub path_index: usize,
}

/// 仅 404/405 允许切换端点。
pub fn should_fallback(status: u16) -> bool {
    matches!(status, 404 | 405)
}

/// WinHTTP / 网络错误码到中文文案。错误信息绝不包含 API Key。
pub fn map_network_error(code: u32) -> FetchError {
    let message = match code {
        12002 => "请求超时，请检查网络。".to_string(),
        12007 => "无法解析 opencode.ai，请检查 DNS。".to_string(),
        12029 | 12030 | 12175 => format!("无法连接 opencode.ai（错误 {code}）。"),
        _ => format!("网络请求失败（错误 {code}）。"),
    };
    FetchError {
        message,
        auth: false,
        status: None,
    }
}

/// HTTP 状态码到中文错误文案。
pub fn map_http_error(status: u16, body: &str) -> FetchError {
    let (message, auth) = match status {
        401 => (
            "API Key 无效或已失效（401），请检查后重新保存。".to_string(),
            true,
        ),
        403 => {
            if body.to_lowercase().contains("subscription") {
                (
                    "该 API Key 未开通 OpenCode Go 订阅（403）。".to_string(),
                    true,
                )
            } else {
                let detail = serde_json::from_str::<serde_json::Value>(body)
                    .ok()
                    .and_then(|value| {
                        value
                            .get("error")
                            .and_then(|error| error.get("message"))
                            .and_then(|message| message.as_str())
                            .map(str::to_string)
                    })
                    .filter(|message| !message.is_empty())
                    .unwrap_or_else(|| "未知原因".to_string());
                (
                    format!("该 API Key 无权访问 OpenCode Go（403）：{detail}"),
                    true,
                )
            }
        }
        404 | 405 => (
            "用量接口地址不可用（404），请检查网络或稍后重试。".to_string(),
            false,
        ),
        429 => ("请求过于频繁（429），请稍后重试。".to_string(), false),
        500..=599 => (format!("OpenCode 服务暂时不可用（{status}）。"), false),
        _ => (format!("请求失败（HTTP {status}）。"), false),
    };
    FetchError {
        message,
        auth,
        status: Some(status),
    }
}

fn win32_code_from_hresult(code: i32) -> u32 {
    let hr = code as u32;
    if hr >> 16 == 0x8007 {
        hr & 0xFFFF
    } else {
        hr
    }
}

fn error_from_hresult(err: &Error) -> FetchError {
    map_network_error(win32_code_from_hresult(err.code().0))
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// HINTERNET 的 RAII 包装；空句柄不关闭。
struct WinHttpHandle(*mut c_void);

impl WinHttpHandle {
    fn new(raw: *mut c_void) -> Option<Self> {
        (!raw.is_null()).then_some(Self(raw))
    }

    fn get(&self) -> *mut c_void {
        self.0
    }
}

impl Drop for WinHttpHandle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
}

fn add_header(request: *mut c_void, header: &str) -> Result<(), FetchError> {
    let encoded: Vec<u16> = header.encode_utf16().collect();
    unsafe {
        WinHttpAddRequestHeaders(
            request,
            &encoded,
            WINHTTP_ADDREQ_FLAG_ADD | WINHTTP_ADDREQ_FLAG_REPLACE,
        )
    }
    .map_err(|err| error_from_hresult(&err))
}

/// 执行一次请求，返回 (HTTP 状态码, 响应体文本)。
fn request_once(key: &str, install_id: &str, path: &str) -> Result<(u16, String), FetchError> {
    if key.chars().any(|c| c == '\r' || c == '\n')
        || install_id.chars().any(|c| c == '\r' || c == '\n')
    {
        return Err(FetchError {
            message: "API Key 包含非法字符。".to_string(),
            auth: false,
            status: None,
        });
    }

    let agent = wide("OpenCodeGoMonitor/0.1.0");
    let mut raw_session = unsafe {
        WinHttpOpen(
            PCWSTR::from_raw(agent.as_ptr()),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        )
    };
    if raw_session.is_null() {
        raw_session = unsafe {
            WinHttpOpen(
                PCWSTR::from_raw(agent.as_ptr()),
                WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
                PCWSTR::null(),
                PCWSTR::null(),
                0,
            )
        };
    }
    let session = WinHttpHandle::new(raw_session).ok_or_else(|| {
        let code = unsafe { GetLastError() };
        map_network_error(code.0)
    })?;

    unsafe { WinHttpSetTimeouts(session.get(), 5_000, 5_000, 10_000, 15_000) }
        .map_err(|err| error_from_hresult(&err))?;

    let host = wide(HOST);
    let raw_connect =
        unsafe { WinHttpConnect(session.get(), PCWSTR::from_raw(host.as_ptr()), PORT, 0) };
    let connect = WinHttpHandle::new(raw_connect).ok_or_else(|| {
        let code = unsafe { GetLastError() };
        map_network_error(code.0)
    })?;

    let verb = wide("GET");
    let object = wide(path);
    let raw_request = unsafe {
        WinHttpOpenRequest(
            connect.get(),
            PCWSTR::from_raw(verb.as_ptr()),
            PCWSTR::from_raw(object.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            null_mut(),
            WINHTTP_FLAG_SECURE,
        )
    };
    let request = WinHttpHandle::new(raw_request).ok_or_else(|| {
        let code = unsafe { GetLastError() };
        map_network_error(code.0)
    })?;

    // 可选 TLS 1.2/1.3；失败不影响请求。
    let protocols =
        (WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2 | WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_3).to_ne_bytes();
    unsafe {
        let _ = WinHttpSetOption(
            Some(request.get() as *const c_void),
            WINHTTP_OPTION_SECURE_PROTOCOLS,
            Some(&protocols),
        );
    }

    add_header(request.get(), &format!("Authorization: Bearer {key}\r\n"))?;
    add_header(request.get(), "Accept: application/json\r\n")?;
    add_header(request.get(), "Accept-Encoding: identity\r\n")?;
    add_header(request.get(), "User-Agent: OpenCodeGoMonitor/0.1.0\r\n")?;
    add_header(
        request.get(),
        &format!("x-opencode-session: {install_id}\r\n"),
    )?;

    unsafe { WinHttpSendRequest(request.get(), None, None, 0, 0, 0) }
        .map_err(|err| error_from_hresult(&err))?;
    unsafe { WinHttpReceiveResponse(request.get(), null_mut()) }
        .map_err(|err| error_from_hresult(&err))?;

    let mut status: u32 = 0;
    let mut status_len: u32 = std::mem::size_of::<u32>() as u32;
    unsafe {
        WinHttpQueryHeaders(
            request.get(),
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some(&mut status as *mut u32 as *mut c_void),
            &mut status_len,
            null_mut(),
        )
    }
    .map_err(|err| error_from_hresult(&err))?;

    let mut body: Vec<u8> = Vec::new();
    let mut buffer = [0u8; READ_CHUNK];
    loop {
        let mut read: u32 = 0;
        unsafe {
            WinHttpReadData(
                request.get(),
                buffer.as_mut_ptr() as *mut c_void,
                READ_CHUNK as u32,
                &mut read,
            )
        }
        .map_err(|err| error_from_hresult(&err))?;
        if read == 0 {
            break;
        }
        let read = read as usize;
        if body.len() + read > MAX_BODY_BYTES {
            return Err(FetchError {
                message: "用量响应格式异常：响应体过大。".to_string(),
                auth: false,
                status: Some(status as u16),
            });
        }
        body.extend_from_slice(&buffer[..read]);
    }

    Ok((status as u16, String::from_utf8_lossy(&body).into_owned()))
}

/// 从 `preferred` 端点开始请求；仅 404/405 时切换另一个端点。
pub fn fetch_usage(
    key: &str,
    install_id: &str,
    preferred: usize,
) -> Result<FetchSuccess, FetchError> {
    let start = preferred % PATHS.len();
    let mut last_fallback: Option<(u16, String)> = None;

    for attempt in 0..PATHS.len() {
        let index = (start + attempt) % PATHS.len();
        let (status, body) = request_once(key, install_id, PATHS[index])?;

        if status == 200 {
            let usage = parse_usage(&body).map_err(|message| FetchError {
                message,
                auth: false,
                status: Some(status),
            })?;
            return Ok(FetchSuccess {
                usage,
                path_index: index,
            });
        }

        if attempt + 1 < PATHS.len() && should_fallback(status) {
            last_fallback = Some((status, body));
            continue;
        }

        return Err(map_http_error(status, &body));
    }

    let (status, body) = last_fallback.unwrap_or((404, String::new()));
    Err(map_http_error(status, &body))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_only_for_404_and_405() {
        assert!(should_fallback(404));
        assert!(should_fallback(405));
        assert!(!should_fallback(401));
        assert!(!should_fallback(403));
        assert!(!should_fallback(200));
        assert!(!should_fallback(429));
        assert!(!should_fallback(500));
    }

    #[test]
    fn maps_401_to_auth_error() {
        let err = map_http_error(401, "");
        assert!(err.auth);
        assert_eq!(err.status, Some(401));
        assert_eq!(
            err.message,
            "API Key 无效或已失效（401），请检查后重新保存。"
        );
    }

    #[test]
    fn maps_403_subscription() {
        let err = map_http_error(403, r#"{"error":{"message":"Subscription required"}}"#);
        assert!(err.auth);
        assert_eq!(err.message, "该 API Key 未开通 OpenCode Go 订阅（403）。");
    }

    #[test]
    fn maps_403_other_with_server_message() {
        let err = map_http_error(403, r#"{"error":{"message":"This key has no Go access"}}"#);
        assert!(err.auth);
        assert_eq!(
            err.message,
            "该 API Key 无权访问 OpenCode Go（403）：This key has no Go access"
        );
    }

    #[test]
    fn maps_404_and_405_to_endpoint_error() {
        for status in [404u16, 405] {
            let err = map_http_error(status, "");
            assert!(!err.auth);
            assert_eq!(
                err.message,
                "用量接口地址不可用（404），请检查网络或稍后重试。"
            );
        }
    }

    #[test]
    fn maps_429() {
        let err = map_http_error(429, "");
        assert!(!err.auth);
        assert_eq!(err.message, "请求过于频繁（429），请稍后重试。");
    }

    #[test]
    fn maps_5xx() {
        for status in [500u16, 502, 503] {
            let err = map_http_error(status, "");
            assert_eq!(
                err.message,
                format!("OpenCode 服务暂时不可用（{status}）。")
            );
            assert!(!err.auth);
        }
    }

    #[test]
    fn maps_network_error_codes() {
        assert_eq!(map_network_error(12002).message, "请求超时，请检查网络。");
        assert_eq!(
            map_network_error(12007).message,
            "无法解析 opencode.ai，请检查 DNS。"
        );
        assert_eq!(
            map_network_error(12029).message,
            "无法连接 opencode.ai（错误 12029）。"
        );
        assert_eq!(
            map_network_error(12175).message,
            "无法连接 opencode.ai（错误 12175）。"
        );
        assert!(map_network_error(12002).status.is_none());
    }

    #[test]
    fn extracts_win32_code_from_hresult() {
        // HRESULT_FROM_WIN32(12002) == 0x80072EE2
        assert_eq!(win32_code_from_hresult(0x80072EE2u32 as i32), 12002);
        assert_eq!(win32_code_from_hresult(0x0000_0005), 5);
    }

    #[test]
    fn rejects_header_injection() {
        let err = request_once("sk-bad\r\nX: y", "id", PATHS[0]).unwrap_err();
        assert_eq!(err.message, "API Key 包含非法字符。");
    }
}
