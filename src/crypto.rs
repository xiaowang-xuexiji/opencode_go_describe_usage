use std::ffi::c_void;

use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{LocalFree, HLOCAL};
use windows::Win32::Security::Cryptography::{
    CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
};

/// 固定 entropy，保证同一用户下只有本应用能解开密文。
const ENTROPY: &[u8] = b"opencode-go-monitor-v1";

fn blob(data: &[u8]) -> CRYPT_INTEGER_BLOB {
    CRYPT_INTEGER_BLOB {
        cbData: data.len() as u32,
        pbData: data.as_ptr() as *mut u8,
    }
}

/// DPAPI 加密（当前 Windows 用户），返回 base64 字符串。
pub fn protect(plain: &str) -> Result<String, String> {
    if plain.is_empty() {
        return Err("无法加密 API Key：内容为空。".to_string());
    }
    let data = plain.as_bytes();
    let input = blob(data);
    let entropy = blob(ENTROPY);
    let mut output = CRYPT_INTEGER_BLOB::default();

    unsafe {
        CryptProtectData(
            &input,
            PCWSTR::null(),
            Some(&entropy),
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
    }
    .map_err(|err| format!("无法加密 API Key：{err}"))?;

    let bytes =
        unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize) }.to_vec();
    unsafe {
        let _ = LocalFree(Some(HLOCAL(output.pbData as *mut c_void)));
    }
    Ok(STANDARD.encode(bytes))
}

/// 解密 `protect` 产生的 base64 密文；失败时绝不回退明文。
pub fn unprotect(encoded: &str) -> Result<String, String> {
    if encoded.is_empty() {
        return Err("无法解密 API Key：密文为空。".to_string());
    }
    let data = STANDARD
        .decode(encoded)
        .map_err(|err| format!("无法解密 API Key：无效的 Base64 数据（{err}）。"))?;
    let input = blob(&data);
    let entropy = blob(ENTROPY);
    let mut output = CRYPT_INTEGER_BLOB::default();

    unsafe {
        CryptUnprotectData(
            &input,
            None,
            Some(&entropy),
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
    }
    .map_err(|err| format!("无法解密 API Key：{err}"))?;

    let bytes =
        unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize) }.to_vec();
    unsafe {
        let _ = LocalFree(Some(HLOCAL(output.pbData as *mut c_void)));
    }
    String::from_utf8(bytes).map_err(|_| "无法解密 API Key：内容不是有效的 UTF-8。".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dpapi_round_trip() {
        let encoded = protect("sk-test-123").unwrap();
        assert!(!encoded.is_empty());
        assert_ne!(encoded, "sk-test-123");
        assert_eq!(unprotect(&encoded).unwrap(), "sk-test-123");
    }

    #[test]
    fn rejects_empty_plaintext() {
        assert!(protect("").is_err());
        assert!(unprotect("").is_err());
    }

    #[test]
    fn rejects_garbage_ciphertext() {
        assert!(unprotect("not-base64!!").is_err());
        assert!(unprotect("aGVsbG8=").is_err());
    }
}
