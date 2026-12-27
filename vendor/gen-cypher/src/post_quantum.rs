#![allow(deprecated)]

use std::fmt;

use ml_kem::{
    Ciphertext, Decapsulate, DecapsulationKey768, DecapsulationKey1024, Encapsulate,
    EncapsulationKey768, EncapsulationKey1024, ExpandedDecapsulationKey, ExpandedKeyEncoding, Kem,
    KeyExport, MlKem768, MlKem1024, TryKeyInit,
};
use subtle::ConstantTimeEq;
use zeroize::{Zeroize, Zeroizing};

use crate::primitives::{MAX_INPUT_LEN, pae, u16le, u64le, xgen_kdf};
use crate::{Error, Result};

const KEY_WRAP_DOMAIN: &[u8] = b"xgen:v5:pq-keywrap:hidden-header";
const KEY_WRAP_VERSION: u8 = 5;
const SUITE_MLKEM768: u16 = 0x0303;
const SUITE_MLKEM1024: u16 = 0x0505;
const PUBLIC_KEY_COMMIT_LEN: usize = 64;
const NONCE_LEN: usize = 32;
const SALT_LEN: usize = 32;
const META_LEN: usize = 1 + 2 + 2 + 2 + PUBLIC_KEY_COMMIT_LEN + SALT_LEN;
const TAG_LEN: usize = 64;
const FIXED_LEN: usize = NONCE_LEN + META_LEN;
const MAX_AAD_LEN: usize = 64 * 1024;

/// Supported post-quantum key provisioning suites.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum PostQuantumSuite {
    MlKem768,
    #[default]
    MlKem1024,
}

impl PostQuantumSuite {
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::MlKem768 => "ML-KEM-768",
            Self::MlKem1024 => "ML-KEM-1024",
        }
    }

    const fn id(self) -> u16 {
        match self {
            Self::MlKem768 => SUITE_MLKEM768,
            Self::MlKem1024 => SUITE_MLKEM1024,
        }
    }

    #[must_use]
    pub const fn public_key_len(self) -> usize {
        match self {
            Self::MlKem768 => 1184,
            Self::MlKem1024 => 1568,
        }
    }

    #[must_use]
    pub const fn secret_key_len(self) -> usize {
        match self {
            Self::MlKem768 => 2400,
            Self::MlKem1024 => 3168,
        }
    }

    #[must_use]
    pub const fn ciphertext_len(self) -> usize {
        match self {
            Self::MlKem768 => 1088,
            Self::MlKem1024 => 1568,
        }
    }

    fn from_id(id: u16) -> Result<Self> {
        match id {
            SUITE_MLKEM768 => Ok(Self::MlKem768),
            SUITE_MLKEM1024 => Ok(Self::MlKem1024),
            _ => Err(Error::Authentication),
        }
    }

    fn infer_from_public_key(public_key: &[u8]) -> Option<Self> {
        match public_key.len() {
            1184 => Some(Self::MlKem768),
            1568 => Some(Self::MlKem1024),
            _ => None,
        }
    }
}

/// Raw key material matching Noble's ML-KEM byte encodings.
pub struct PostQuantumKeyPair {
    pub suite: PostQuantumSuite,
    pub public_key: Vec<u8>,
    /// Legacy expanded FIPS decapsulation key used by the JavaScript API.
    pub secret_key: Vec<u8>,
    pub public_key_commit: Vec<u8>,
}

impl fmt::Debug for PostQuantumKeyPair {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("PostQuantumKeyPair")
            .field("suite", &self.suite)
            .field("public_key_len", &self.public_key.len())
            .field("secret_key", &"[REDACTED]")
            .field("public_key_commit_len", &self.public_key_commit.len())
            .finish()
    }
}

impl Drop for PostQuantumKeyPair {
    fn drop(&mut self) {
        self.public_key.zeroize();
        self.secret_key.zeroize();
        self.public_key_commit.zeroize();
    }
}

/// Metadata exposed by the non-authenticating envelope inspector.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WrappedKeyInfo {
    pub suite: PostQuantumSuite,
    pub wrapped_key_length: usize,
    pub kem_ciphertext_length: usize,
    pub public_key_commit: Vec<u8>,
    pub authenticated: bool,
}

struct ParsedEnvelope<'a> {
    suite: PostQuantumSuite,
    header: &'a [u8],
    wrapped_key_len: usize,
    public_key_commit: Vec<u8>,
    kem_ciphertext: &'a [u8],
    tag: &'a [u8],
    wrapped_key: &'a [u8],
}

/// Generates raw keys compatible with `generatePostQuantumKeyPair`.
///
/// Production generation always uses the OS random source.
///
/// # Errors
/// Returns an error if key commitment fails.
pub fn generate_post_quantum_key_pair(suite: PostQuantumSuite) -> Result<PostQuantumKeyPair> {
    let (public_key, secret_key) = match suite {
        PostQuantumSuite::MlKem768 => {
            let (decapsulation_key, encapsulation_key) = MlKem768::generate_keypair();
            (
                encapsulation_key.to_bytes().as_slice().to_vec(),
                decapsulation_key.to_expanded_bytes().as_slice().to_vec(),
            )
        }
        PostQuantumSuite::MlKem1024 => {
            let (decapsulation_key, encapsulation_key) = MlKem1024::generate_keypair();
            (
                encapsulation_key.to_bytes().as_slice().to_vec(),
                decapsulation_key.to_expanded_bytes().as_slice().to_vec(),
            )
        }
    };
    let public_key_commit = post_quantum_public_key_commit(&public_key, suite)?;
    Ok(PostQuantumKeyPair {
        suite,
        public_key,
        secret_key,
        public_key_commit,
    })
}

/// Computes the 64-byte v3 public-key commitment.
///
/// # Errors
///
/// Returns an error when the public key length does not match the selected suite.
pub fn post_quantum_public_key_commit(
    public_key: &[u8],
    suite: PostQuantumSuite,
) -> Result<Vec<u8>> {
    if public_key.len() != suite.public_key_len() {
        return Err(Error::InvalidArgument("invalid ML-KEM public key length"));
    }
    let suite_id = u16le(suite.id());
    let key_len = u64le(public_key.len() as u64);
    xgen_kdf(
        PUBLIC_KEY_COMMIT_LEN,
        "pq:public-key:commit:v3",
        &[&suite_id, &key_len, public_key],
        None,
    )
}

/// Wraps a 32- or 64-byte symmetric key in the JavaScript v3 provisioning envelope.
///
/// # Errors
///
/// Returns an error for invalid key/AAD lengths, random-source failure, or invalid ML-KEM data.
pub fn wrap_symmetric_key(
    key_to_wrap: &[u8],
    recipient_public_key: &[u8],
    suite: Option<PostQuantumSuite>,
    aad: Option<&[u8]>,
) -> Result<Vec<u8>> {
    validate_symmetric_key(key_to_wrap)?;
    validate_aad(aad)?;
    let suite = suite
        .or_else(|| PostQuantumSuite::infer_from_public_key(recipient_public_key))
        .unwrap_or_default();
    if recipient_public_key.len() != suite.public_key_len() {
        return Err(Error::InvalidArgument("invalid ML-KEM public key length"));
    }
    let (mut kem_ciphertext, mut shared_secret) = encapsulate(suite, recipient_public_key)?;
    let mut nonce = random_bytes(NONCE_LEN)?;
    let mut salt = random_bytes(SALT_LEN)?;
    let mut public_key_commit = post_quantum_public_key_commit(recipient_public_key, suite)?;
    let mut metadata = Vec::with_capacity(META_LEN);
    metadata.push(KEY_WRAP_VERSION);
    metadata.extend_from_slice(&u16le(suite.id()));
    let wrapped_key_len = u16::try_from(key_to_wrap.len())
        .map_err(|_| Error::Limit("wrapped key length exceeds u16"))?;
    let kem_ciphertext_len = u16::try_from(kem_ciphertext.len())
        .map_err(|_| Error::Limit("ML-KEM ciphertext length exceeds u16"))?;
    metadata.extend_from_slice(&u16le(wrapped_key_len));
    metadata.extend_from_slice(&u16le(kem_ciphertext_len));
    metadata.extend_from_slice(&public_key_commit);
    metadata.extend_from_slice(&salt);
    if metadata.len() != META_LEN {
        return Err(Error::Crypto("invalid provisioning metadata length"));
    }
    let mut metadata_mask = xgen_kdf(
        META_LEN,
        "pq:keywrap:meta:mask:v5",
        &[KEY_WRAP_DOMAIN, &nonce],
        None,
    )?;
    let mut masked_metadata = xor_bytes(&metadata, &metadata_mask)?;
    let mut header = concat_checked(&[&nonce, &masked_metadata, &kem_ciphertext])?;
    let mut wrap_key = xgen_kdf(
        64,
        &format!("pq:keywrap:wrap:{}:v5", suite.name()),
        &[KEY_WRAP_DOMAIN, &header, aad.unwrap_or_default()],
        Some(&shared_secret),
    )?;
    let mut mac_key = xgen_kdf(
        64,
        &format!("pq:keywrap:mac:{}:v5", suite.name()),
        &[KEY_WRAP_DOMAIN, &header, aad.unwrap_or_default()],
        Some(&shared_secret),
    )?;
    let key_len = u64le(key_to_wrap.len() as u64);
    let mut mask = xgen_kdf(
        key_to_wrap.len(),
        &format!("pq:keywrap:mask:{}:v5", suite.name()),
        &[KEY_WRAP_DOMAIN, &header, aad.unwrap_or_default(), &key_len],
        Some(&wrap_key),
    )?;
    let mut wrapped_key = xor_bytes(key_to_wrap, &mask)?;
    let mut tag_input = pae(&[
        KEY_WRAP_DOMAIN,
        &header,
        &wrapped_key,
        aad.unwrap_or_default(),
    ])?;
    let mut tag = xgen_kdf(
        TAG_LEN,
        &format!("pq:keywrap:tag:{}:v5", suite.name()),
        &[&tag_input],
        Some(&mac_key),
    )?;
    let envelope = concat_checked(&[&header, &tag, &wrapped_key])?;

    kem_ciphertext.zeroize();
    shared_secret.zeroize();
    nonce.zeroize();
    salt.zeroize();
    public_key_commit.zeroize();
    metadata.zeroize();
    metadata_mask.zeroize();
    masked_metadata.zeroize();
    header.zeroize();
    wrap_key.zeroize();
    mac_key.zeroize();
    mask.zeroize();
    wrapped_key.zeroize();
    tag_input.zeroize();
    tag.zeroize();
    Ok(envelope)
}

/// Authenticates and unwraps a JavaScript or Rust provisioning envelope.
///
/// # Errors
///
/// Returns an error when metadata or keys are invalid, or authentication fails.
pub fn unwrap_symmetric_key(
    envelope: &[u8],
    recipient_secret_key: &[u8],
    aad: Option<&[u8]>,
) -> Result<Vec<u8>> {
    validate_aad(aad)?;
    let parsed = parse_envelope(envelope)?;
    if recipient_secret_key.len() != parsed.suite.secret_key_len() {
        return Err(Error::InvalidArgument("invalid ML-KEM secret key length"));
    }
    let (shared_secret, recipient_commit) =
        decapsulate(parsed.suite, recipient_secret_key, parsed.kem_ciphertext)?;
    let mac_key = Zeroizing::new(xgen_kdf(
        64,
        &format!("pq:keywrap:mac:{}:v5", parsed.suite.name()),
        &[KEY_WRAP_DOMAIN, parsed.header, aad.unwrap_or_default()],
        Some(&shared_secret),
    )?);
    let tag_input = Zeroizing::new(pae(&[
        KEY_WRAP_DOMAIN,
        parsed.header,
        parsed.wrapped_key,
        aad.unwrap_or_default(),
    ])?);
    let expected_tag = Zeroizing::new(xgen_kdf(
        TAG_LEN,
        &format!("pq:keywrap:tag:{}:v5", parsed.suite.name()),
        &[&tag_input],
        Some(&mac_key),
    )?);
    if !bool::from(parsed.tag.ct_eq(&expected_tag)) {
        return Err(Error::Authentication);
    }
    // The encapsulator can choose authenticated metadata. Also bind it to the
    // public key obtained from the validated recipient decapsulation key.
    if !bool::from(parsed.public_key_commit.ct_eq(&recipient_commit)) {
        return Err(Error::Authentication);
    }
    let wrap_key = Zeroizing::new(xgen_kdf(
        64,
        &format!("pq:keywrap:wrap:{}:v5", parsed.suite.name()),
        &[KEY_WRAP_DOMAIN, parsed.header, aad.unwrap_or_default()],
        Some(&shared_secret),
    )?);
    let wrapped_len = u64le(parsed.wrapped_key_len as u64);
    let mask = Zeroizing::new(xgen_kdf(
        parsed.wrapped_key_len,
        &format!("pq:keywrap:mask:{}:v5", parsed.suite.name()),
        &[
            KEY_WRAP_DOMAIN,
            parsed.header,
            aad.unwrap_or_default(),
            &wrapped_len,
        ],
        Some(&wrap_key),
    )?);
    let mut key = Zeroizing::new(xor_bytes(parsed.wrapped_key, &mask)?);
    validate_symmetric_key(&key).map_err(|_| Error::Authentication)?;
    Ok(std::mem::take(&mut *key))
}

/// Parses visible/masked metadata without authenticating it, matching the JS inspector.
///
/// # Errors
///
/// Returns an error if the envelope metadata is malformed.
pub fn inspect_wrapped_key(envelope: &[u8]) -> Result<WrappedKeyInfo> {
    let parsed = parse_envelope(envelope)?;
    Ok(WrappedKeyInfo {
        suite: parsed.suite,
        wrapped_key_length: parsed.wrapped_key_len,
        kem_ciphertext_length: parsed.kem_ciphertext.len(),
        public_key_commit: parsed.public_key_commit,
        authenticated: false,
    })
}

fn parse_envelope(input: &[u8]) -> Result<ParsedEnvelope<'_>> {
    if input.len() < FIXED_LEN + TAG_LEN {
        return Err(Error::Authentication);
    }
    let nonce = &input[..NONCE_LEN];
    let masked_metadata = &input[NONCE_LEN..FIXED_LEN];
    let mut metadata_mask = xgen_kdf(
        META_LEN,
        "pq:keywrap:meta:mask:v5",
        &[KEY_WRAP_DOMAIN, nonce],
        None,
    )?;
    let mut metadata = xor_bytes(masked_metadata, &metadata_mask)?;
    metadata_mask.zeroize();
    if metadata[0] != KEY_WRAP_VERSION {
        metadata.zeroize();
        return Err(Error::Authentication);
    }
    let suite = PostQuantumSuite::from_id(u16::from_le_bytes([metadata[1], metadata[2]]))?;
    let wrapped_key_len = usize::from(u16::from_le_bytes([metadata[3], metadata[4]]));
    let kem_ciphertext_len = usize::from(u16::from_le_bytes([metadata[5], metadata[6]]));
    if !matches!(wrapped_key_len, 32 | 64) || kem_ciphertext_len != suite.ciphertext_len() {
        metadata.zeroize();
        return Err(Error::Authentication);
    }
    let public_key_commit = metadata[7..7 + PUBLIC_KEY_COMMIT_LEN].to_vec();
    let header_len = FIXED_LEN
        .checked_add(kem_ciphertext_len)
        .ok_or(Error::Authentication)?;
    let expected_len = header_len
        .checked_add(TAG_LEN)
        .and_then(|length| length.checked_add(wrapped_key_len))
        .ok_or(Error::Authentication)?;
    if input.len() != expected_len {
        metadata.zeroize();
        return Err(Error::Authentication);
    }
    metadata.zeroize();
    Ok(ParsedEnvelope {
        suite,
        header: &input[..header_len],
        wrapped_key_len,
        public_key_commit,
        kem_ciphertext: &input[FIXED_LEN..header_len],
        tag: &input[header_len..header_len + TAG_LEN],
        wrapped_key: &input[header_len + TAG_LEN..],
    })
}

fn encapsulate(suite: PostQuantumSuite, public_key: &[u8]) -> Result<(Vec<u8>, Vec<u8>)> {
    match suite {
        PostQuantumSuite::MlKem768 => {
            let key = EncapsulationKey768::new_from_slice(public_key)
                .map_err(|_| Error::InvalidArgument("invalid ML-KEM-768 public key"))?;
            let (ciphertext, shared_secret) = key.encapsulate();
            Ok((
                ciphertext.as_slice().to_vec(),
                shared_secret.as_slice().to_vec(),
            ))
        }
        PostQuantumSuite::MlKem1024 => {
            let key = EncapsulationKey1024::new_from_slice(public_key)
                .map_err(|_| Error::InvalidArgument("invalid ML-KEM-1024 public key"))?;
            let (ciphertext, shared_secret) = key.encapsulate();
            Ok((
                ciphertext.as_slice().to_vec(),
                shared_secret.as_slice().to_vec(),
            ))
        }
    }
}

fn decapsulate(
    suite: PostQuantumSuite,
    secret_key: &[u8],
    ciphertext: &[u8],
) -> Result<(Zeroizing<Vec<u8>>, Vec<u8>)> {
    match suite {
        PostQuantumSuite::MlKem768 => {
            let expanded = Zeroizing::new(
                ExpandedDecapsulationKey::<MlKem768>::try_from(secret_key)
                    .map_err(|_| Error::Authentication)?,
            );
            let key = DecapsulationKey768::from_expanded_bytes(&expanded)
                .map_err(|_| Error::Authentication)?;
            let ciphertext =
                Ciphertext::<MlKem768>::try_from(ciphertext).map_err(|_| Error::Authentication)?;
            let commit = post_quantum_public_key_commit(
                key.encapsulation_key().to_bytes().as_slice(),
                suite,
            )?;
            Ok((
                Zeroizing::new(key.decapsulate(&ciphertext).as_slice().to_vec()),
                commit,
            ))
        }
        PostQuantumSuite::MlKem1024 => {
            let expanded = Zeroizing::new(
                ExpandedDecapsulationKey::<MlKem1024>::try_from(secret_key)
                    .map_err(|_| Error::Authentication)?,
            );
            let key = DecapsulationKey1024::from_expanded_bytes(&expanded)
                .map_err(|_| Error::Authentication)?;
            let ciphertext =
                Ciphertext::<MlKem1024>::try_from(ciphertext).map_err(|_| Error::Authentication)?;
            let commit = post_quantum_public_key_commit(
                key.encapsulation_key().to_bytes().as_slice(),
                suite,
            )?;
            Ok((
                Zeroizing::new(key.decapsulate(&ciphertext).as_slice().to_vec()),
                commit,
            ))
        }
    }
}

fn validate_symmetric_key(key: &[u8]) -> Result<()> {
    if !matches!(key.len(), 32 | 64) {
        return Err(Error::InvalidArgument(
            "symmetric key must be 32 or 64 bytes",
        ));
    }
    if key.iter().fold(0u8, |acc, byte| acc | byte) == 0 {
        return Err(Error::InvalidArgument(
            "symmetric key must not be all zeroes",
        ));
    }
    if key.len() == 64 && bool::from(key[..32].ct_eq(&key[32..])) {
        return Err(Error::InvalidArgument(
            "symmetric key must not repeat the same 32-byte half",
        ));
    }
    Ok(())
}

fn validate_aad(aad: Option<&[u8]>) -> Result<()> {
    if aad.is_some_and(|value| value.len() > MAX_AAD_LEN) {
        return Err(Error::Limit("provisioning AAD too large"));
    }
    Ok(())
}

fn xor_bytes(input: &[u8], mask: &[u8]) -> Result<Vec<u8>> {
    if mask.is_empty() {
        return Err(Error::InvalidArgument("empty XOR mask"));
    }
    Ok(input
        .iter()
        .enumerate()
        .map(|(index, byte)| byte ^ mask[index % mask.len()])
        .collect())
}

fn concat_checked(parts: &[&[u8]]) -> Result<Vec<u8>> {
    let total = parts.iter().try_fold(0usize, |sum, part| {
        sum.checked_add(part.len())
            .filter(|length| *length <= MAX_INPUT_LEN)
            .ok_or(Error::Limit("provisioning envelope too large"))
    })?;
    let mut output = Vec::with_capacity(total);
    for part in parts {
        output.extend_from_slice(part);
    }
    Ok(output)
}

fn random_bytes(length: usize) -> Result<Vec<u8>> {
    let mut output = vec![0u8; length];
    getrandom::fill(&mut output).map_err(|_| Error::Crypto("secure random source unavailable"))?;
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_inconsistent_recipient_commitment_with_valid_mac() {
        let key: Vec<u8> = (1..=64).collect();
        let aad = b"recipient-binding-regression";
        for suite in [PostQuantumSuite::MlKem768, PostQuantumSuite::MlKem1024] {
            let pair = generate_post_quantum_key_pair(suite).unwrap();
            let valid = wrap_symmetric_key(&key, &pair.public_key, Some(suite), Some(aad)).unwrap();
            let parsed = parse_envelope(&valid).unwrap();
            let (shared, _) = decapsulate(suite, &pair.secret_key, parsed.kem_ciphertext).unwrap();
            let mut header = parsed.header.to_vec();
            // The mask is public. Change only the claimed public-key commitment,
            // then compute a consistent wrapping mask and MAC as a sender can.
            header[NONCE_LEN + 7] ^= 1;
            let wrap_key = Zeroizing::new(
                xgen_kdf(
                    64,
                    &format!("pq:keywrap:wrap:{}:v5", suite.name()),
                    &[KEY_WRAP_DOMAIN, &header, aad],
                    Some(&shared),
                )
                .unwrap(),
            );
            let mask = Zeroizing::new(
                xgen_kdf(
                    key.len(),
                    &format!("pq:keywrap:mask:{}:v5", suite.name()),
                    &[KEY_WRAP_DOMAIN, &header, aad, &u64le(key.len() as u64)],
                    Some(&wrap_key),
                )
                .unwrap(),
            );
            let wrapped = xor_bytes(&key, &mask).unwrap();
            let mac_key = Zeroizing::new(
                xgen_kdf(
                    64,
                    &format!("pq:keywrap:mac:{}:v5", suite.name()),
                    &[KEY_WRAP_DOMAIN, &header, aad],
                    Some(&shared),
                )
                .unwrap(),
            );
            let tag_input = pae(&[KEY_WRAP_DOMAIN, &header, &wrapped, aad]).unwrap();
            let tag = xgen_kdf(
                TAG_LEN,
                &format!("pq:keywrap:tag:{}:v5", suite.name()),
                &[&tag_input],
                Some(&mac_key),
            )
            .unwrap();
            let inconsistent = concat_checked(&[&header, &tag, &wrapped]).unwrap();
            assert_ne!(
                inspect_wrapped_key(&inconsistent)
                    .unwrap()
                    .public_key_commit,
                pair.public_key_commit
            );
            assert!(matches!(
                unwrap_symmetric_key(&inconsistent, &pair.secret_key, Some(aad)),
                Err(Error::Authentication)
            ));
            assert_eq!(
                unwrap_symmetric_key(&valid, &pair.secret_key, Some(aad)).unwrap(),
                key
            );
        }
    }

    #[test]
    fn provisioning_roundtrip_for_both_suites() {
        let key: Vec<u8> = (1..=64).collect();
        for suite in [PostQuantumSuite::MlKem768, PostQuantumSuite::MlKem1024] {
            let pair = generate_post_quantum_key_pair(suite).unwrap();
            let envelope = wrap_symmetric_key(
                &key,
                &pair.public_key,
                Some(suite),
                Some(b"provisioning-aad"),
            )
            .unwrap();
            let info = inspect_wrapped_key(&envelope).unwrap();
            assert_eq!(info.suite, suite);
            assert!(!info.authenticated);
            assert_eq!(
                unwrap_symmetric_key(&envelope, &pair.secret_key, Some(b"provisioning-aad"))
                    .unwrap(),
                key
            );
        }
    }
}
