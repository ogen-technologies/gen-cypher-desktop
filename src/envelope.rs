//! Authenticated XGEN v7 envelopes shared by keyrings and the separate profile catalog.
use crate::error::*;
use argon2::{Algorithm, Argon2, Block, Params, Version};
use gen_cypher::{
    FileCipher, FileOptions,
    vault::{Handle, KdfEncoding, KdfPart, KdfSalt, Usage, Vault},
};
use serde::{Serialize, de::DeserializeOwned};
use std::ffi::CStr;
use zeroize::Zeroizing;
pub(crate) const DEVICE: &CStr = c"device:/dev/tpmrm0";
pub(crate) const LOCAL: &[u8; 8] = b"KRYLOC01";
pub(crate) const KEY: &[u8; 8] = b"KRYKEY01";
pub(crate) const BUNDLE: &[u8; 8] = b"KRYRNG01";
const FIXED: usize = 44;
pub(crate) const DESKTOP: &[u8; 8] = b"KRYDES01";
pub(crate) const PROFILE: &[u8; 8] = b"KRYPRF01";
// V1 is read-only. V2 uses a separately chosen pattern and remains portable.
pub(crate) const LEGACY_BACKUP: &[u8; 8] = b"KRYPBK01";
pub(crate) const BACKUP: &[u8; 8] = b"KRYPBK02";

pub(crate) const MAX_INPUT: u64 = 4 * 1024 * 1024;
pub fn has_key_header(header: &[u8; 8]) -> bool {
    [
        LOCAL,
        DESKTOP,
        KEY,
        BUNDLE,
        PROFILE,
        LEGACY_BACKUP,
        BACKUP,
        crate::colors::MAGIC,
        crate::backups::MAGIC,
    ]
    .contains(&header)
}
const HEADER_SALT: std::ops::Range<usize> = 10..26;
pub(crate) const HEADER_ID: std::ops::Range<usize> = 26..42;

unsafe extern "C" {
    fn gcd_tpm(
        device: *const libc::c_char,
        create: i32,
        auth: *const u8,
        value: *mut u8,
        blob: *mut u8,
        capacity: usize,
    ) -> i32;
}
pub(crate) struct Envelope {
    pub(crate) header: Vec<u8>,
    pub(crate) seal: Handle,
    pub(crate) outer: Handle,
}
pub(crate) fn prefix(kind: &[u8; 8]) -> Result<Vec<u8>> {
    let mut h = kind.to_vec();
    h.extend(gen_cypher::SUITE_ID.to_be_bytes());
    h.extend(random::<32>()?);
    h.extend([0, 0]);
    Ok(h)
}
pub(crate) fn split<'a>(data: &'a [u8], accepted: &[&[u8; 8]]) -> Result<(&'a [u8], &'a [u8])> {
    check(
        data.len() >= FIXED && data[8..10] == gen_cypher::SUITE_ID.to_be_bytes(),
        INVALID,
    )?;
    let len = u16::from_be_bytes([data[42], data[43]]) as usize;
    check(accepted.iter().any(|tag| data.starts_with(*tag)), INVALID)?;
    check(
        if data.starts_with(LOCAL) {
            (1..=4096).contains(&len)
        } else {
            len == 0
        },
        INVALID,
    )?;
    check(data.len() > FIXED + len, INVALID)?;
    Ok(data.split_at(FIXED + len))
}
fn valid_pattern(input: &[u8]) -> bool {
    (8..=16).contains(&input.len())
        && input
            .iter()
            .enumerate()
            .all(|(i, p)| (1..=16).contains(p) && !input[..i].contains(p))
}
pub(crate) fn derive(
    v: &mut Vault,
    mut header: Vec<u8>,
    password: &[u8],
    device: &CStr,
    enroll: bool,
) -> Result<Envelope> {
    crate::operation::checkpoint()?;
    let desktop = header.starts_with(DESKTOP) || header.starts_with(PROFILE);
    if header.starts_with(PROFILE) || header.starts_with(BACKUP) {
        check(
            valid_pattern(password),
            Error("Reliez entre 8 et 16 points distincts."),
        )?;
    } else {
        check(
            password.len() <= crate::abi::PASSWORD_MAX as usize
                && std::str::from_utf8(password).is_ok_and(|s| s.chars().count() >= 12),
            Error("Utilisez une phrase secrète de 12 caractères minimum."),
        )?;
    }
    let local = header.starts_with(LOCAL);
    let params = Params::new(256 * 1024, 3, 4, Some(64)).map_err(|_| LIMIT)?;
    let mut output = Zeroizing::new([0u8; 64]);
    {
        let mut blocks = Zeroizing::new(vec![Block::default(); params.block_count()]);
        Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
            .hash_password_into_with_memory(
                password,
                &header[HEADER_SALT],
                &mut *output,
                &mut *blocks,
            )
            .map_err(|_| LIMIT)?;
    }
    // A lock may have arrived during Argon2. Avoid prompting for or creating
    // a persistent device factor for an obsolete request.
    crate::operation::checkpoint()?;
    let mut factor = Zeroizing::new([0u8; 32]);
    if local {
        let creating = header.len() == FIXED;
        if creating {
            getrandom::fill(&mut *factor).map_err(|_| TPM)?;
            header.resize(FIXED + 4096, 0);
        }
        let blob = &mut header[FIXED..];
        let n = unsafe {
            gcd_tpm(
                device.as_ptr(),
                creating as i32,
                output.as_ptr(),
                factor.as_mut_ptr(),
                blob.as_mut_ptr(),
                blob.len(),
            )
        };
        check(n >= 0, if creating { TPM } else { TPM_UNLOCK })?;
        if creating {
            check(n > 0 && n <= 4096, TPM)?;
            header[42..44].copy_from_slice(&(n as u16).to_be_bytes());
            header.truncate(FIXED + n as usize);
        }
    }
    if desktop {
        factor =
            crate::device::desktop_factor(&header[HEADER_ID], header.starts_with(PROFILE), enroll)?;
    }
    crate::operation::checkpoint()?;
    let key = v.import_secret(Usage::KdfSecret32, &mut output[32..])?;
    let mut second = None;
    let derived = (|| {
        let mut parts = vec![KdfPart::Public(&header[..10]), KdfPart::Secret(key)];
        if local || desktop {
            let h = v.import_secret(Usage::KdfSecret32, &mut *factor)?;
            second = Some(h);
            parts.push(KdfPart::Secret(h));
        }
        v.hkdf_pair(
            &parts,
            KdfEncoding::LengthPrefixedBe32,
            KdfSalt::Public(&header[HEADER_ID]),
            if header.starts_with(BACKUP) {
                b"krypted/profile/v2/portable-pattern"
            } else if header.starts_with(PROFILE) || header.starts_with(LEGACY_BACKUP) {
                b"krypted/profile/v1/catalog"
            } else {
                b"krypted/keys/v1/sealing-and-catalog"
            },
            [Usage::SealingKey, Usage::XgenK512],
        )
    })();
    v.destroy(key)?;
    if let Some(h) = second {
        v.destroy(h)?;
    }
    let [seal, outer] = derived?;
    Ok(Envelope {
        header,
        seal,
        outer,
    })
}
impl Envelope {
    pub(crate) fn release(self, v: &mut Vault) {
        let _ = v.destroy(self.seal);
        let _ = v.destroy(self.outer);
    }
    pub(crate) fn encode(&self, v: &Vault, data: &impl Serialize) -> Result<Vec<u8>> {
        let mut out = self.header.clone();
        let body = Zeroizing::new(serde_json::to_vec(data)?);
        check(body.len() <= 1024 * 1024, LIMIT)?;
        let x = v.xgen(self.outer, Default::default())?;
        FileCipher::new(&x).encode_v3(
            &mut body.as_slice(),
            &mut out,
            body.len() as u64,
            FileOptions {
                aad: Some(&self.header),
                max_output_bytes: MAX_INPUT - FIXED as u64 - 4096,
                chunk_size: 8192,
                ..Default::default()
            },
        )?;
        Ok(out)
    }
    pub(crate) fn read_json<T: DeserializeOwned>(&self, v: &Vault, mut bytes: &[u8]) -> Result<T> {
        let x = v.xgen(self.outer, Default::default())?;
        let mut body = Zeroizing::new(Vec::new());
        FileCipher::new(&x).decode_v3(
            &mut bytes,
            &mut *body,
            FileOptions {
                aad: Some(&self.header),
                max_output_bytes: 1024 * 1024,
                ..Default::default()
            },
        )?;
        check(bytes.is_empty(), INVALID)?;
        Ok(serde_json::from_slice(&body)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pattern_range_and_unique_points() {
        assert!(valid_pattern(&[1, 2, 3, 4, 5, 6, 7, 16]));
        assert!(!valid_pattern(&[1, 2, 3, 4, 5, 6, 7, 1]));
        assert!(!valid_pattern(&[1, 2, 3, 4, 5, 6, 7]));
        assert!(!valid_pattern(&[0, 2, 3, 4, 5, 6, 7, 8]));
        assert!(!valid_pattern(&[1, 2, 3, 4, 5, 6, 7, 17]));
    }
}
