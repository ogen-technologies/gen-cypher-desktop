//! Public protocol outputs and HKDF steps that keep every intermediate key in the vault.
use super::{
    Handle, KdfAlgorithm, KdfEncoding, KdfPart, KdfSalt, MAX_HANDLES, MAX_MESSAGE,
    MAX_PUBLIC_INPUT, MAX_SECRET_BYTES, Result, Usage, Vault, VaultError, bounded,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use hkdf::Hkdf;
use sha3::{
    CShake256, CShake256Core, Digest, Sha3_512,
    digest::{ExtendableOutput, Update, XofReader},
};
use sha3_utils::{bytepad, encode_string, right_encode_bytes};
use subtle::ConstantTimeEq;
use zeroize::{Zeroize, Zeroizing};

fn kmac_output(
    key: &[u8],
    message: &[u8],
    customization: &[u8],
    length: usize,
) -> Zeroizing<Vec<u8>> {
    let mut mac = CShake256::from_core(CShake256Core::new_with_function_name(
        b"KMAC",
        customization,
    ));
    for item in bytepad::<136, _>([encode_string(key)]) {
        mac.update(item.as_bytes());
    }
    mac.update(message);
    mac.update(right_encode_bytes(length).as_bytes());
    let mut output = Zeroizing::new(vec![0; length]);
    mac.finalize_xof().read(&mut output);
    output
}

impl Vault {
    /// Create an independently owned handle with a narrower use for the same KDF bytes.
    /// This is not a derivation and supplies no cryptographic domain separation.
    ///
    /// # Errors
    /// Only KDF64 -> XGEN/MAC/SAS and KDF32 -> sealing are allowed. Rejects stale handles or limits.
    pub fn bind_usage(&mut self, source: Handle, usage: Usage) -> Result<Handle> {
        let entry = self.entries.get(&source).ok_or(VaultError::HandleClosed)?;
        if !matches!(
            (entry.usage, usage),
            (
                Usage::KdfSecret,
                Usage::XgenK512 | Usage::MacKey | Usage::SasKey
            ) | (Usage::KdfSecret32, Usage::SealingKey)
        ) {
            return Err(VaultError::HandleUsage);
        }
        self.reserve(entry.bytes.len())?;
        self.insert(usage, entry.bytes.clone())
    }

    fn salt_bytes(&self, salt: KdfSalt<'_>) -> Result<Zeroizing<Vec<u8>>> {
        match salt {
            KdfSalt::Public(bytes) => {
                bounded(bytes, MAX_PUBLIC_INPUT)?;
                Ok(Zeroizing::new(bytes.to_vec()))
            }
            KdfSalt::Secret(handle) => self.ikm(&[handle]),
        }
    }

    /// HKDF with either a public salt or a secret salt handle (e.g. a ratchet root).
    ///
    /// # Errors
    /// Rejects invalid usages, stale handles, or input/storage limits.
    pub fn hkdf_with_salt(
        &mut self,
        parts: &[KdfPart<'_>],
        encoding: KdfEncoding,
        salt: KdfSalt<'_>,
        info: &[u8],
        usage: Usage,
    ) -> Result<Handle> {
        let salt = self.salt_bytes(salt)?;
        self.derive_composed(
            KdfAlgorithm::HkdfSha3_512,
            parts,
            encoding,
            &salt,
            info,
            usage,
        )
    }

    /// One HKDF-Expand of L = size(outputs[0]) + size(outputs[1]), split in order.
    /// Both handles are published together; no raw output or caller-chosen slicing is exposed.
    ///
    /// # Errors
    /// Rejects invalid usages, stale handles, or input/storage limits; errors allocate no handles.
    pub fn hkdf_pair(
        &mut self,
        parts: &[KdfPart<'_>],
        encoding: KdfEncoding,
        salt: KdfSalt<'_>,
        info: &[u8],
        outputs: [Usage; 2],
    ) -> Result<[Handle; 2]> {
        let first = outputs[0].derivable()?;
        let second = outputs[1].derivable()?;
        let length = first.material_len() + second.material_len();
        if self.entries.len() + 2 > MAX_HANDLES || self.secret_bytes + length > MAX_SECRET_BYTES {
            return Err(VaultError::Limit);
        }
        bounded(info, MAX_PUBLIC_INPUT)?;
        let salt = self.salt_bytes(salt)?;
        let ikm = self.compose(parts, encoding)?;
        let mut output = Zeroizing::new(vec![0; length]);
        Hkdf::<Sha3_512>::new(Some(&salt), &ikm)
            .expand(info, &mut output)
            .map_err(|_| VaultError::Crypto)?;
        let first_handle = self.insert(
            first,
            Zeroizing::new(output[..first.material_len()].to_vec()),
        )?;
        match self.insert(
            second,
            Zeroizing::new(output[first.material_len()..].to_vec()),
        ) {
            Ok(second_handle) => Ok([first_handle, second_handle]),
            Err(error) => {
                let _ = self.destroy(first_handle);
                Err(error)
            }
        }
    }

    /// SP 800-185 KMAC256 tag. Only a dedicated MAC key may release this public output.
    /// The output length is part of KMAC's `right_encode(L)`, not a truncation of a longer tag.
    ///
    /// # Errors
    /// Rejects wrong/closed handles, lengths outside 16..128 bytes, or oversized inputs.
    pub fn mac_tag(
        &self,
        key: Handle,
        message: &[u8],
        customization: &[u8],
        length: usize,
    ) -> Result<Vec<u8>> {
        bounded(message, MAX_MESSAGE)?;
        bounded(customization, MAX_PUBLIC_INPUT)?;
        if !(16..=128).contains(&length) {
            return Err(VaultError::InvalidArgument);
        }
        let key = self.material(key, Usage::MacKey)?;
        Ok(kmac_output(key, message, customization, length).to_vec())
    }

    /// Constant-time comparison of the expected KMAC256 tag for the supplied public length.
    ///
    /// # Errors
    /// Same key, input and length checks as `mac_tag`.
    pub fn verify_mac(
        &self,
        key: Handle,
        message: &[u8],
        customization: &[u8],
        tag: &[u8],
    ) -> Result<bool> {
        let expected = self.mac_tag(key, message, customization, tag.len())?;
        Ok(bool::from(expected.ct_eq(tag)))
    }

    /// Quiet's current pairing SAS: six decimal digits from its dedicated verification exporter.
    ///
    /// # Errors
    /// Rejects wrong/closed handles or a transcript hash other than 32 bytes.
    pub fn quiet_pairing_sas(&self, exporter: Handle, transcript_hash: &[u8]) -> Result<String> {
        if transcript_hash.len() != 32 {
            return Err(VaultError::InvalidArgument);
        }
        let key = self.material(exporter, Usage::SasKey)?;
        let message = format!("quiet:pairing-sas:v3:{}", STANDARD.encode(transcript_hash));
        let output = kmac_output(key, message.as_bytes(), b"quiet:pairing-sas:kmac256:v4", 64);
        let value =
            (u32::from(output[0]) * 65_536 + u32::from(output[1]) * 256 + u32::from(output[2]))
                % 1_000_000;
        Ok(format!("{value:06}"))
    }

    /// Quiet conversation-key fingerprint, raw 32-byte SHA3-512 prefix. No arbitrary hash oracle.
    ///
    /// # Errors
    /// Rejects closed handles or uses other than KDF key material and XGEN K512.
    pub fn quiet_fingerprint(&self, handle: Handle) -> Result<Vec<u8>> {
        let entry = self.entries.get(&handle).ok_or(VaultError::HandleClosed)?;
        if !matches!(
            entry.usage,
            Usage::KdfSecret | Usage::KdfSecret32 | Usage::XgenK512 | Usage::XgenK256
        ) {
            return Err(VaultError::HandleUsage);
        }
        let mut hash = Sha3_512::new();
        Digest::update(&mut hash, b"quiet:conversation-key-fingerprint:sha3-512:v1");
        Digest::update(&mut hash, &entry.bytes);
        let mut output = hash.finalize();
        let fingerprint = output[..32].to_vec();
        output[..].zeroize();
        Ok(fingerprint)
    }
}
