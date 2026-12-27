//! Device availability is diagnostic. The stored header decides which factor is required.
use crate::error::*;
use std::ffi::CString;
use std::io::ErrorKind;
use std::os::unix::fs::OpenOptionsExt;
use zeroize::Zeroizing;

unsafe extern "C" {
    fn gcd_factor(id: *const libc::c_char, new_value: *const libc::c_char, dest: *mut u8) -> i32;
    fn gcd_cancel_secret();
}

pub fn cancel() {
    unsafe { gcd_cancel_secret() }
}

pub fn desktop_factor(id: &[u8], profile: bool, enroll: bool) -> Result<Zeroizing<[u8; 32]>> {
    let kind = if profile { "profile" } else { "ring" };
    let name = CString::new(format!("{kind}-{}", hex::encode(id))).map_err(|_| INVALID)?;
    let mut proposed = Zeroizing::new([0u8; 65]);
    let mut actual = Zeroizing::new([0u8; 65]);
    let mut factor = Zeroizing::new([0u8; 32]);
    let source = if enroll {
        getrandom::fill(&mut *factor).map_err(|_| LIMIT)?;
        hex::encode_to_slice(factor.as_slice(), &mut proposed[..64]).map_err(|_| INVALID)?;
        proposed.as_ptr().cast()
    } else {
        std::ptr::null()
    };
    check(
        unsafe { gcd_factor(name.as_ptr(), source, actual.as_mut_ptr()) } == 1,
        Error(
            "Secret Service indisponible ou secret local absent. Déverrouillez le trousseau de connexion Linux ou restaurez une sauvegarde.",
        ),
    )?;
    hex::decode_to_slice(&actual[..64], &mut *factor).map_err(|_| AUTH)?;
    Ok(factor)
}

pub fn remove_profile_factor(id: &str) -> bool {
    let Ok(name) = CString::new(format!("profile-{id}")) else {
        return false;
    };
    unsafe { gcd_factor(name.as_ptr(), std::ptr::null(), std::ptr::null_mut()) == 1 }
}

fn classify(result: std::io::Result<()>, detected: bool) -> &'static str {
    match result {
        Ok(()) => "ready",
        Err(e) if e.kind() == ErrorKind::PermissionDenied => "permission",
        Err(e) if e.kind() == ErrorKind::NotFound && detected => "hidden",
        Err(e) if e.kind() == ErrorKind::NotFound => "absent",
        Err(e) if e.raw_os_error() == Some(libc::EBUSY) => "busy",
        Err(_) => "error",
    }
}
pub fn tpm_status() -> &'static str {
    let result = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open("/dev/tpmrm0")
        .map(|_| ());
    classify(
        result,
        std::path::Path::new("/sys/class/tpmrm/tpmrm0").exists(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn permission_denial_is_distinct_from_absent_or_unexposed_device() {
        assert_eq!(classify(Ok(()), true), "ready");
        assert_eq!(
            classify(Err(ErrorKind::PermissionDenied.into()), true),
            "permission"
        );
        assert_eq!(classify(Err(ErrorKind::NotFound.into()), true), "hidden");
        assert_eq!(classify(Err(ErrorKind::NotFound.into()), false), "absent");
        assert_eq!(
            classify(Err(std::io::Error::from_raw_os_error(libc::EBUSY)), true),
            "busy"
        );
    }
}
