use super::AuthError;

const NAMESPACE: &str = "Headroom/";

fn target_name(key: &str) -> String {
    format!("{NAMESPACE}{key}")
}

#[cfg(windows)]
pub fn write_secret(key: &str, secret: &str) -> Result<(), AuthError> {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Security::Credentials::{
        CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredWriteW,
    };

    let mut target_w: Vec<u16> = target_name(key).encode_utf16().chain([0]).collect();
    let blob = secret.as_bytes();
    let cred = CREDENTIALW {
        Flags: 0,
        Type: CRED_TYPE_GENERIC,
        TargetName: target_w.as_mut_ptr(),
        Comment: null_mut(),
        LastWritten: unsafe { std::mem::zeroed() },
        CredentialBlobSize: blob.len() as u32,
        CredentialBlob: blob.as_ptr() as *mut u8,
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        AttributeCount: 0,
        Attributes: null_mut(),
        TargetAlias: null_mut(),
        UserName: null_mut(),
    };
    let _ = null::<u8>();
    let ok = unsafe { CredWriteW(&cred, 0) };
    if ok == 0 {
        return Err(AuthError::Platform(
            std::io::Error::last_os_error().to_string(),
        ));
    }
    Ok(())
}

#[cfg(windows)]
pub fn read_secret(key: &str) -> Result<Option<String>, AuthError> {
    use std::ptr::null_mut;
    use windows_sys::Win32::Security::Credentials::{
        CRED_TYPE_GENERIC, CREDENTIALW, CredFree, CredReadW,
    };

    let target_w: Vec<u16> = target_name(key).encode_utf16().chain([0]).collect();
    let mut ptr: *mut CREDENTIALW = null_mut();
    let ok = unsafe { CredReadW(target_w.as_ptr(), CRED_TYPE_GENERIC, 0, &mut ptr) };
    if ok == 0 || ptr.is_null() {
        return Ok(None);
    }
    let result = unsafe {
        let cred = &*ptr;
        let bytes =
            std::slice::from_raw_parts(cred.CredentialBlob, cred.CredentialBlobSize as usize);
        String::from_utf8(bytes.to_vec()).map_err(|e| AuthError::InvalidFormat(e.to_string()))
    };
    unsafe { CredFree(ptr.cast()) };
    result.map(Some)
}

#[cfg(windows)]
pub fn delete_secret(key: &str) -> Result<(), AuthError> {
    use windows_sys::Win32::Security::Credentials::{CRED_TYPE_GENERIC, CredDeleteW};

    let target_w: Vec<u16> = target_name(key).encode_utf16().chain([0]).collect();
    let _ = unsafe { CredDeleteW(target_w.as_ptr(), CRED_TYPE_GENERIC, 0) };
    Ok(())
}

#[cfg(not(windows))]
pub fn write_secret(_key: &str, _secret: &str) -> Result<(), AuthError> {
    Err(AuthError::Platform(
        "Credential Manager is Windows-only".to_string(),
    ))
}

#[cfg(not(windows))]
pub fn read_secret(_key: &str) -> Result<Option<String>, AuthError> {
    Ok(None)
}

#[cfg(not(windows))]
pub fn delete_secret(_key: &str) -> Result<(), AuthError> {
    Ok(())
}
