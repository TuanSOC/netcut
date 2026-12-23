//! Encryption bound to the current Windows account, and that account's name.

use windows_sys::Win32::{
    Foundation::LocalFree,
    Security::Cryptography::{CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB},
    System::WindowsProgramming::GetUserNameW,
};

use super::error::{AppError, AppResult};

fn blob(data: &[u8]) -> CRYPT_INTEGER_BLOB {
    CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr().cast_mut() }
}

/// # Safety
/// `out` must have been filled by a successful DPAPI call.
unsafe fn take(out: CRYPT_INTEGER_BLOB) -> Vec<u8> {
    let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
    LocalFree(out.pbData.cast());
    v
}

pub fn protect(plain: &str) -> AppResult<Vec<u8>> {
    let mut out = CRYPT_INTEGER_BLOB::default();
    let null: *const u16 = std::ptr::null();
    // SAFETY: input lives through the call; output is copied and freed by `take`.
    unsafe {
        let ok = CryptProtectData(
            &blob(plain.as_bytes()),
            null,
            null.cast(),
            null.cast(),
            null.cast(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out,
        );
        if ok == 0 {
            return Err(AppError::Internal("Windows could not encrypt the password".into()));
        }
        Ok(take(out))
    }
}

/// Fails when the data was encrypted by another Windows account or computer.
pub fn unprotect(secret: &[u8]) -> AppResult<String> {
    let mut out = CRYPT_INTEGER_BLOB::default();
    let null: *const u16 = std::ptr::null();
    // SAFETY: as in `protect`.
    let plain = unsafe {
        let ok = CryptUnprotectData(
            &blob(secret),
            std::ptr::null_mut(),
            null.cast(),
            null.cast(),
            null.cast(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out,
        );
        if ok == 0 {
            return Err(AppError::Internal(
                "the saved router password belongs to another Windows account; connect the router again".into(),
            ));
        }
        take(out)
    };
    String::from_utf8(plain).map_err(|_| AppError::Internal("saved password is damaged".into()))
}

/// Windows account name, recorded with administrative actions.
pub fn windows_user() -> String {
    let mut buf = [0u16; 257];
    let mut len = buf.len() as u32;
    // SAFETY: buffer and length match; on success `len` includes the terminator.
    let ok = unsafe { GetUserNameW(buf.as_mut_ptr(), &mut len) };
    if ok == 0 || len == 0 {
        return "unknown".into();
    }
    String::from_utf16_lossy(&buf[..len as usize - 1])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_tampering() {
        let mut s = protect("mật khẩu").unwrap();
        assert!(!String::from_utf8_lossy(&s).contains("khẩu"));
        assert_eq!(unprotect(&s).unwrap(), "mật khẩu");
        let last = s.len() - 1;
        s[last] ^= 1;
        assert!(unprotect(&s).is_err());
        assert!(!windows_user().is_empty());
    }
}
