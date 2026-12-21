//! Secret storage. On Windows a secret is a generic credential in Windows
//! Credential Manager ("Windows Kimlik Bilgileri"), encrypted for the signed-in
//! user by DPAPI and visible under Control Panel > Credential Manager.

use anyhow::Result;

/// Reads the secret stored under `target`, or None when there is none.
#[cfg(windows)]
pub fn read(target: &str) -> Result<Option<String>> {
    use windows::Win32::Foundation::ERROR_NOT_FOUND;
    use windows::Win32::Security::Credentials::{CRED_TYPE_GENERIC, CREDENTIALW, CredFree, CredReadW};
    use windows::core::HSTRING;

    let mut cred: *mut CREDENTIALW = std::ptr::null_mut();
    match unsafe { CredReadW(&HSTRING::from(target), CRED_TYPE_GENERIC, None, &mut cred) } {
        Ok(()) => {}
        Err(e) if e.code() == ERROR_NOT_FOUND.to_hresult() => return Ok(None),
        Err(e) => return Err(e.into()),
    }
    let text = unsafe {
        let blob = std::slice::from_raw_parts((*cred).CredentialBlob, (*cred).CredentialBlobSize as usize);
        let text = String::from_utf8(blob.to_vec());
        CredFree(cred as *const _);
        text
    };
    Ok(Some(text?))
}

/// Creates or replaces the secret under `target`, for this user on this machine.
#[cfg(windows)]
pub fn write(target: &str, secret: &str) -> Result<()> {
    use windows::Win32::Security::Credentials::{
        CRED_MAX_CREDENTIAL_BLOB_SIZE, CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredWriteW,
    };
    use windows::core::PWSTR;

    anyhow::ensure!(
        secret.len() <= CRED_MAX_CREDENTIAL_BLOB_SIZE as usize,
        "secret too large for Credential Manager ({} bytes)",
        secret.len()
    );
    let mut name: Vec<u16> = target.encode_utf16().chain(Some(0)).collect();
    let mut blob = secret.as_bytes().to_vec();
    let cred = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: PWSTR(name.as_mut_ptr()),
        CredentialBlobSize: blob.len() as u32,
        CredentialBlob: blob.as_mut_ptr(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        ..Default::default()
    };
    unsafe { CredWriteW(&cred, 0)? };
    Ok(())
}

/// Removes the secret; a missing one is not an error.
#[cfg(windows)]
pub fn delete(target: &str) -> Result<()> {
    use windows::Win32::Foundation::ERROR_NOT_FOUND;
    use windows::Win32::Security::Credentials::{CRED_TYPE_GENERIC, CredDeleteW};
    use windows::core::HSTRING;

    match unsafe { CredDeleteW(&HSTRING::from(target), CRED_TYPE_GENERIC, None) } {
        Err(e) if e.code() != ERROR_NOT_FOUND.to_hresult() => Err(e.into()),
        _ => Ok(()),
    }
}

// Other platforms keep the secret in a file in the data folder until a
// keychain backend exists there.
#[cfg(not(windows))]
fn fallback(target: &str) -> std::path::PathBuf {
    crate::paths::data_dir().join(format!("{}.secret", target.replace(['/', '\\', ':'], "_")))
}

#[cfg(not(windows))]
pub fn read(target: &str) -> Result<Option<String>> {
    match std::fs::read_to_string(fallback(target)) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

#[cfg(not(windows))]
pub fn write(target: &str, secret: &str) -> Result<()> {
    Ok(std::fs::write(fallback(target), secret)?)
}

#[cfg(not(windows))]
pub fn delete(target: &str) -> Result<()> {
    let _ = std::fs::remove_file(fallback(target));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_read_replace_delete() {
        let target = format!("YtUploader/test-{}", std::process::id());
        assert_eq!(read(&target).unwrap(), None);
        write(&target, "first").unwrap();
        write(&target, "second ğüş").unwrap();
        assert_eq!(read(&target).unwrap().as_deref(), Some("second ğüş"));
        delete(&target).unwrap();
        assert_eq!(read(&target).unwrap(), None);
        delete(&target).unwrap();
    }
}
