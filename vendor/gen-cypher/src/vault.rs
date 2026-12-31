//! Opaque, bounded secret storage. See `android/PQ_API.md` for the wire and KDF contracts.
//! No secret export exists: only public values and authenticated sealed blobs leave this module.

use crate::{GenCypher, SymmetricOptions};
use chacha20poly1305::{
    XChaCha20Poly1305, XNonce,
    aead::{AeadInPlace, KeyInit},
};
use hkdf::Hkdf;
use ml_dsa::{Keypair, MlDsa65, Signature, SigningKey, VerifyingKey};
use ml_kem::{
    Ciphertext, Decapsulate, DecapsulationKey768, EncapsulationKey768, KeyExport, MlKem768,
    TryKeyInit,
};
use sha3::{
    CShake256, CShake256Core, Sha3_512,
    digest::{ExtendableOutput, Update, XofReader},
};
use sha3_utils::{bytepad, encode_string, right_encode_bytes};
use std::{
    collections::HashMap,
    sync::{Mutex, OnceLock},
};
use subtle::ConstantTimeEq;
use zeroize::{Zeroize, Zeroizing};

pub const MAX_HANDLES: usize = 256;
pub const MAX_SECRET_BYTES: usize = 16 * 1024;
pub const MAX_KDF_INPUTS: usize = 16;
pub const MAX_KDF_PARTS: usize = 32;
pub const MAX_PUBLIC_INPUT: usize = 64 * 1024;
pub const MAX_MESSAGE: usize = 16 * 1024 * 1024;
pub const MAX_SEALED_BYTES: usize = 112;
const SEAL_HEADER: &[u8; 8] = b"GCSL\x03\x01\x00\x00";
const SEAL_DOMAIN: &[u8] = b"gen-cypher:sealed-material:v3";

/// Stable errors; no material or attacker-controlled detail is formatted.
#[derive(Debug, thiserror::Error)]
pub enum VaultError {
    #[error("E_INVALID_ARGUMENT")]
    InvalidArgument,
    #[error("E_INVALID_KEY")]
    InvalidKey,
    #[error("E_HANDLE_CLOSED")]
    HandleClosed,
    #[error("E_HANDLE_USAGE")]
    HandleUsage,
    #[error("E_LIMIT")]
    Limit,
    #[error("E_RANDOM")]
    Random,
    #[error("E_AUTHENTICATION")]
    Authentication,
    #[error("E_INTERNAL")]
    Internal,
    #[error("E_CRYPTO")]
    Crypto,
}
pub type Result<T> = std::result::Result<T, VaultError>;

/// Tokens are process-local identifiers, never addresses or serialized key material.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct Handle(u64);
impl Handle {
    #[must_use]
    pub const fn from_id(id: u64) -> Self {
        Self(id)
    }
    #[must_use]
    pub const fn id(self) -> u64 {
        self.0
    }
}

/// Exact ordered KDF input. Public framing belongs to the calling protocol.
pub enum KdfPart<'a> {
    Secret(Handle),
    Public(&'a [u8]),
}

#[derive(Clone, Copy)]
pub enum KdfAlgorithm {
    HkdfSha3_512,
    Kmac256,
    Blake3,
}

#[derive(Clone, Copy)]
pub enum KdfEncoding {
    Concat,
    LengthPrefixedBe32,
}

#[derive(Clone, Copy)]
pub enum KdfSalt<'a> {
    Public(&'a [u8]),
    Secret(Handle),
}

/// The usage tag is checked for every operation and authenticated inside sealed material.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum Usage {
    MlKem768Private = 1,
    MlDsa65Private = 2,
    SharedSecret = 3,
    KdfSecret = 4,
    XgenK512 = 5,
    SealingKey = 6,
    KdfSecret32 = 7,
    MacKey = 8,
    SasKey = 9,
    /// Gen-Cypher Desktop extension. A distinct sealed usage, never a KDF or sealing key.
    XgenK256 = 0x80,
}
impl Usage {
    #[must_use]
    pub const fn material_len(self) -> usize {
        match self {
            Self::MlKem768Private
            | Self::KdfSecret
            | Self::XgenK512
            | Self::MacKey
            | Self::SasKey => 64,
            _ => 32,
        }
    }
    ///
    /// # Errors
    /// Rejects unknown usage identifiers.
    pub fn from_id(value: u8) -> Result<Self> {
        match value {
            1 => Ok(Self::MlKem768Private),
            2 => Ok(Self::MlDsa65Private),
            3 => Ok(Self::SharedSecret),
            4 => Ok(Self::KdfSecret),
            5 => Ok(Self::XgenK512),
            6 => Ok(Self::SealingKey),
            7 => Ok(Self::KdfSecret32),
            8 => Ok(Self::MacKey),
            9 => Ok(Self::SasKey),
            0x80 => Ok(Self::XgenK256),
            _ => Err(VaultError::InvalidArgument),
        }
    }
    fn derivable(self) -> Result<Self> {
        match self {
            Self::KdfSecret
            | Self::KdfSecret32
            | Self::XgenK512
            | Self::SealingKey
            | Self::MacKey
            | Self::SasKey => Ok(self),
            _ => Err(VaultError::HandleUsage),
        }
    }
}

struct Material {
    usage: Usage,
    bytes: Zeroizing<Vec<u8>>,
}

/// One vault owns all its handles. Dropping it destroys all stored material.
/// Android uses one mutex to serialize operations, bounding temporary memory as well as storage.
#[derive(Default)]
pub struct Vault {
    entries: HashMap<Handle, Material>,
    secret_bytes: usize,
}

// A random starting point and a checked process-global counter prevent reuse, including across
// different Vault instances. Tokens are capabilities within a trusted process, not an ACL.
fn next_handle() -> Result<Handle> {
    static NEXT: OnceLock<Mutex<Option<u64>>> = OnceLock::new();
    let mut next = NEXT
        .get_or_init(|| Mutex::new(None))
        .lock()
        .map_err(|_| VaultError::Internal)?;
    let current = if let Some(value) = *next {
        value
    } else {
        let mut random = [0u8; 8];
        getrandom::fill(&mut random).map_err(|_| VaultError::Random)?;
        // Bit 62 separates material tokens from legacy JNI session tokens.
        0x4000_0000_0000_0000 | ((u64::from_le_bytes(random) & 0x1fff_ffff_ffff_ffff) + 1)
    };
    if current >= i64::MAX as u64 {
        return Err(VaultError::Limit);
    }
    *next = Some(current + 1);
    Ok(Handle(current))
}

fn random_bytes(length: usize) -> Result<Zeroizing<Vec<u8>>> {
    let mut bytes = Zeroizing::new(vec![0; length]);
    getrandom::fill(&mut bytes).map_err(|_| VaultError::Random)?;
    Ok(bytes)
}
fn bounded(bytes: &[u8], maximum: usize) -> Result<()> {
    if bytes.len() > maximum {
        Err(VaultError::Limit)
    } else {
        Ok(())
    }
}
fn kem_key(seed: &[u8]) -> Result<DecapsulationKey768> {
    let seed = Zeroizing::new(ml_kem::Seed::try_from(seed).map_err(|_| VaultError::Internal)?);
    Ok(DecapsulationKey768::from_seed(*seed))
}
fn dsa_key(seed: &[u8]) -> Result<SigningKey<MlDsa65>> {
    let seed = Zeroizing::new(ml_dsa::Seed::try_from(seed).map_err(|_| VaultError::Internal)?);
    Ok(SigningKey::from_seed(&seed))
}

impl Vault {
    fn reserve(&self, bytes: usize) -> Result<()> {
        if self.entries.len() >= MAX_HANDLES || self.secret_bytes + bytes > MAX_SECRET_BYTES {
            Err(VaultError::Limit)
        } else {
            Ok(())
        }
    }
    fn insert(&mut self, usage: Usage, bytes: Zeroizing<Vec<u8>>) -> Result<Handle> {
        if bytes.len() != usage.material_len() {
            return Err(VaultError::InvalidArgument);
        }
        self.reserve(bytes.len())?;
        let handle = next_handle()?;
        self.secret_bytes += bytes.len();
        self.entries.insert(handle, Material { usage, bytes });
        Ok(handle)
    }
    fn material(&self, handle: Handle, usage: Usage) -> Result<&[u8]> {
        let entry = self.entries.get(&handle).ok_or(VaultError::HandleClosed)?;
        if entry.usage != usage {
            return Err(VaultError::HandleUsage);
        }
        Ok(&entry.bytes)
    }
    /// Explicit destruction. A stale token is an error; Kotlin close is idempotent locally.
    ///
    /// # Errors
    /// Rejects stale or foreign handles.
    pub fn destroy(&mut self, handle: Handle) -> Result<()> {
        let entry = self
            .entries
            .remove(&handle)
            .ok_or(VaultError::HandleClosed)?;
        self.secret_bytes -= entry.bytes.len();
        Ok(())
    }
    /// Generate private seeds or symmetric material using the OS random source only.
    ///
    /// # Errors
    /// Rejects shared-secret generation, exhausted storage, or OS random failure.
    pub fn generate(&mut self, usage: Usage) -> Result<Handle> {
        if usage == Usage::SharedSecret {
            return Err(VaultError::HandleUsage);
        }
        self.reserve(usage.material_len())?;
        self.insert(usage, random_bytes(usage.material_len())?)
    }
    /// Inbound recovery roots only. Caller must supply 32 uniformly random bytes, not a password.
    ///
    /// # Errors
    /// Rejects a length other than 32 or exhausted storage.
    pub fn import_recovery_key(&mut self, bytes: &[u8]) -> Result<Handle> {
        if bytes.len() != 32 {
            return Err(VaultError::InvalidArgument);
        }
        self.insert(Usage::SealingKey, Zeroizing::new(bytes.to_vec()))
    }
    /// Import an externally established shared secret (32 bytes) or KDF secret (32/64 bytes).
    /// Always wipes the caller's buffer, including on failure. This does not perform ECDH
    /// or validate a peer's curve point; those checks belong to the producing provider.
    ///
    /// # Errors
    /// Rejects other usages, wrong lengths, an all-zero shared secret, or exhausted storage.
    pub fn import_secret(&mut self, usage: Usage, bytes: &mut [u8]) -> Result<Handle> {
        let result = (|| {
            if !matches!(
                usage,
                Usage::SharedSecret | Usage::KdfSecret | Usage::KdfSecret32
            ) {
                return Err(VaultError::HandleUsage);
            }
            if bytes.len() != usage.material_len() {
                return Err(VaultError::InvalidArgument);
            }
            if usage == Usage::SharedSecret && bool::from(bytes.ct_eq(&[0; 32])) {
                return Err(VaultError::InvalidKey);
            }
            self.reserve(bytes.len())?;
            self.insert(usage, Zeroizing::new(bytes.to_vec()))
        })();
        bytes.zeroize();
        result
    }
    /// Export the canonical FIPS public key corresponding to a private handle.
    ///
    /// # Errors
    /// Rejects stale handles or any usage other than the matching private key type.
    pub fn public_key(&self, handle: Handle, usage: Usage) -> Result<Vec<u8>> {
        let seed = self.material(handle, usage)?;
        match usage {
            Usage::MlKem768Private => Ok(kem_key(seed)?.encapsulation_key().to_bytes().to_vec()),
            Usage::MlDsa65Private => Ok(dsa_key(seed)?.verifying_key().encode().to_vec()),
            _ => Err(VaultError::HandleUsage),
        }
    }
    /// FIPS 203 section 7.2: check both length and canonical coefficient encoding.
    ///
    /// # Errors
    /// Rejects invalid key length or non-canonical coefficients.
    pub fn validate_ml_kem_public_key(public_key: &[u8]) -> Result<()> {
        EncapsulationKey768::new_from_slice(public_key)
            .map(|_| ())
            .map_err(|_| VaultError::InvalidKey)
    }
    /// Encapsulate and retain the shared secret. The returned bytes are only the ciphertext.
    ///
    /// # Errors
    /// Rejects invalid public keys, exhausted storage, or OS random failure.
    pub fn encapsulate(&mut self, public_key: &[u8]) -> Result<(Vec<u8>, Handle)> {
        self.reserve(32)?;
        let key =
            EncapsulationKey768::new_from_slice(public_key).map_err(|_| VaultError::InvalidKey)?;
        let coins = random_bytes(32)?;
        let coins = Zeroizing::new(
            ml_kem::B32::try_from(coins.as_slice()).map_err(|_| VaultError::Internal)?,
        );
        let (ct, secret) = key.encapsulate_deterministic(&coins);
        let secret = Zeroizing::new(secret);
        let handle = self.insert(Usage::SharedSecret, Zeroizing::new(secret.to_vec()))?;
        Ok((ct.to_vec(), handle))
    }
    /// FIPS implicit rejection is preserved: an invalid fixed-size ciphertext produces a
    /// different secret. Authenticate the subsequent protocol message to detect failure.
    ///
    /// # Errors
    /// Rejects stale/wrong-usage handles, invalid ciphertext length, or exhausted storage.
    pub fn decapsulate(&mut self, private: Handle, ciphertext: &[u8]) -> Result<Handle> {
        let key = kem_key(self.material(private, Usage::MlKem768Private)?)?;
        self.reserve(32)?;
        let ct = Ciphertext::<MlKem768>::try_from(ciphertext)
            .map_err(|_| VaultError::InvalidArgument)?;
        let secret = Zeroizing::new(key.decapsulate(&ct));
        self.insert(Usage::SharedSecret, Zeroizing::new(secret.to_vec()))
    }
    /// Pure ML-DSA, randomized, ctx <=255 bytes. No prehash or alternate internal hashes.
    ///
    /// # Errors
    /// Rejects stale/wrong-usage handles, oversized messages/contexts, or OS random failure.
    pub fn sign(&self, private: Handle, message: &[u8], context: &[u8]) -> Result<Vec<u8>> {
        bounded(message, MAX_MESSAGE)?;
        let context_len = u8::try_from(context.len()).map_err(|_| VaultError::InvalidArgument)?;
        let key = dsa_key(self.material(private, Usage::MlDsa65Private)?)?;
        let coins = random_bytes(32)?;
        let rnd = Zeroizing::new(
            ml_dsa::B32::try_from(coins.as_slice()).map_err(|_| VaultError::Internal)?,
        );
        // FIPS 204 Algorithm 2, line 10: M' = BytesToBits(0 || |ctx| || ctx) || M.
        Ok(key
            .expanded_key()
            .sign_internal(&[&[0, context_len], context, message], &rnd)
            .encode()
            .to_vec())
    }
    ///
    /// # Errors
    /// Rejects invalid public key length or oversized message/context. Invalid signatures return false.
    pub fn verify(
        public_key: &[u8],
        message: &[u8],
        context: &[u8],
        signature: &[u8],
    ) -> Result<bool> {
        bounded(message, MAX_MESSAGE)?;
        if context.len() > 255 {
            return Err(VaultError::InvalidArgument);
        }
        let encoded = ml_dsa::EncodedVerifyingKey::<MlDsa65>::try_from(public_key)
            .map_err(|_| VaultError::InvalidKey)?;
        let key = VerifyingKey::decode(&encoded);
        let Ok(sig) = Signature::<MlDsa65>::try_from(signature) else {
            return Ok(false);
        };
        Ok(key.verify_with_context(message, context, &sig))
    }
    fn ikm(&self, handles: &[Handle]) -> Result<Zeroizing<Vec<u8>>> {
        if handles.is_empty() || handles.len() > MAX_KDF_INPUTS {
            return Err(VaultError::InvalidArgument);
        }
        let mut out = Zeroizing::new(Vec::with_capacity(handles.len() * 64));
        for handle in handles {
            let material = self.entries.get(handle).ok_or(VaultError::HandleClosed)?;
            if !matches!(
                material.usage,
                Usage::SharedSecret | Usage::KdfSecret | Usage::KdfSecret32
            ) {
                return Err(VaultError::HandleUsage);
            }
            out.extend_from_slice(&material.bytes);
        }
        Ok(out)
    }
    fn compose(&self, parts: &[KdfPart<'_>], encoding: KdfEncoding) -> Result<Zeroizing<Vec<u8>>> {
        if parts.is_empty() || parts.len() > MAX_KDF_PARTS {
            return Err(VaultError::Limit);
        }
        let mut secret_count = 0;
        let mut public_bytes = 0;
        let mut size = 0;
        for part in parts {
            let length = match part {
                KdfPart::Secret(handle) => {
                    secret_count += 1;
                    let entry = self.entries.get(handle).ok_or(VaultError::HandleClosed)?;
                    if !matches!(
                        entry.usage,
                        Usage::SharedSecret | Usage::KdfSecret | Usage::KdfSecret32
                    ) {
                        return Err(VaultError::HandleUsage);
                    }
                    entry.bytes.len()
                }
                KdfPart::Public(bytes) => {
                    bounded(bytes, MAX_PUBLIC_INPUT)?;
                    public_bytes += bytes.len();
                    bytes.len()
                }
            };
            size += length;
        }
        if secret_count == 0 || secret_count > MAX_KDF_INPUTS || public_bytes > MAX_PUBLIC_INPUT {
            return Err(VaultError::Limit);
        }
        if matches!(encoding, KdfEncoding::LengthPrefixedBe32) {
            size += 4 * parts.len();
        }
        let mut out = Zeroizing::new(Vec::with_capacity(size));
        for part in parts {
            let bytes = match part {
                KdfPart::Secret(handle) => self.entries[handle].bytes.as_slice(),
                KdfPart::Public(bytes) => bytes,
            };
            if matches!(encoding, KdfEncoding::LengthPrefixedBe32) {
                out.extend_from_slice(
                    &u32::try_from(bytes.len())
                        .map_err(|_| VaultError::Limit)?
                        .to_be_bytes(),
                );
            }
            out.extend_from_slice(bytes);
        }
        Ok(out)
    }
    /// Derive from secret handles and public strings with the selected concatenation/BE32 framing.
    /// No implicit label or prehash is inserted. At least one secret is required.
    ///
    /// # Errors
    /// Rejects invalid usages, closed handles, invalid BLAKE3 context or parameter/storage limits.
    pub fn derive_composed(
        &mut self,
        algorithm: KdfAlgorithm,
        parts: &[KdfPart<'_>],
        encoding: KdfEncoding,
        first: &[u8],
        second: &[u8],
        usage: Usage,
    ) -> Result<Handle> {
        let usage = usage.derivable()?;
        bounded(first, MAX_PUBLIC_INPUT)?;
        bounded(second, MAX_PUBLIC_INPUT)?;
        self.reserve(usage.material_len())?;
        let material = self.compose(parts, encoding)?;
        self.derive_material(algorithm, &material, first, second, usage)
    }
    fn derive_material(
        &mut self,
        algorithm: KdfAlgorithm,
        material: &[u8],
        first: &[u8],
        second: &[u8],
        usage: Usage,
    ) -> Result<Handle> {
        let mut output = Zeroizing::new(vec![0; usage.material_len()]);
        match algorithm {
            KdfAlgorithm::HkdfSha3_512 => Hkdf::<Sha3_512>::new(Some(first), material)
                .expand(second, &mut output)
                .map_err(|_| VaultError::Crypto)?,
            KdfAlgorithm::Kmac256 => {
                let mut mac =
                    CShake256::from_core(CShake256Core::new_with_function_name(b"KMAC", second));
                for item in bytepad::<136, _>([encode_string(material)]) {
                    mac.update(item.as_bytes());
                }
                mac.update(first);
                mac.update(right_encode_bytes(output.len()).as_bytes());
                mac.finalize_xof().read(&mut output);
            }
            KdfAlgorithm::Blake3 => {
                let context =
                    std::str::from_utf8(first).map_err(|_| VaultError::InvalidArgument)?;
                if context.is_empty() || !second.is_empty() {
                    return Err(VaultError::InvalidArgument);
                }
                let mut hasher = Zeroizing::new(blake3::Hasher::new_derive_key(context));
                hasher.update(material);
                let mut reader = Zeroizing::new(hasher.finalize_xof());
                reader.fill(&mut output);
            }
        }
        self.insert(usage, output)
    }
    ///
    /// # Errors
    /// Rejects stale/wrong-usage handles, invalid output usage, or parameter/storage limits.
    pub fn hkdf_sha3_512(
        &mut self,
        handles: &[Handle],
        salt: &[u8],
        info: &[u8],
        usage: Usage,
    ) -> Result<Handle> {
        let usage = usage.derivable()?;
        bounded(salt, MAX_PUBLIC_INPUT)?;
        bounded(info, MAX_PUBLIC_INPUT)?;
        self.reserve(usage.material_len())?;
        let ikm = self.ikm(handles)?;
        self.derive_material(KdfAlgorithm::HkdfSha3_512, &ikm, salt, info, usage)
    }
    ///
    /// # Errors
    /// Rejects stale/wrong-usage handles, invalid output usage, or parameter/storage limits.
    pub fn kmac256(
        &mut self,
        handles: &[Handle],
        message: &[u8],
        customization: &[u8],
        usage: Usage,
    ) -> Result<Handle> {
        let usage = usage.derivable()?;
        bounded(message, MAX_PUBLIC_INPUT)?;
        bounded(customization, MAX_PUBLIC_INPUT)?;
        self.reserve(usage.material_len())?;
        let key = self.ikm(handles)?;
        self.derive_material(KdfAlgorithm::Kmac256, &key, message, customization, usage)
    }
    /// BLAKE3 `derive_key` mode with XOF output (64 bytes for K512 / `KdfSecret`).
    ///
    /// # Errors
    /// Rejects empty context, stale/wrong-usage handles, invalid output usage, or limits.
    pub fn blake3_derive_key(
        &mut self,
        handles: &[Handle],
        context: &str,
        usage: Usage,
    ) -> Result<Handle> {
        let usage = usage.derivable()?;
        bounded(context.as_bytes(), MAX_PUBLIC_INPUT)?;
        if context.is_empty() {
            return Err(VaultError::InvalidArgument);
        }
        self.reserve(usage.material_len())?;
        let material = self.ikm(handles)?;
        self.derive_material(
            KdfAlgorithm::Blake3,
            &material,
            context.as_bytes(),
            b"",
            usage,
        )
    }
    /// Construct a Gen Cypher session without an intermediate secret export.
    ///
    /// # Errors
    /// Rejects stale/wrong-usage handles or invalid XGEN options.
    pub fn xgen(&self, handle: Handle, options: SymmetricOptions<'_>) -> Result<GenCypher> {
        let entry = self.entries.get(&handle).ok_or(VaultError::HandleClosed)?;
        if !matches!(entry.usage, Usage::XgenK256 | Usage::XgenK512) {
            return Err(VaultError::HandleUsage);
        }
        GenCypher::new(&entry.bytes, &[], options)
            .map_err(|_| VaultError::InvalidArgument)
    }
    // Desktop extension. A file envelope always requires every handle. No
    // raw key (including the random file key) crosses this API.
    fn file_wrapper(&self, keys: &[Handle]) -> Result<GenCypher> {
        if !(2..=8).contains(&keys.len()) {
            return Err(VaultError::InvalidArgument);
        }
        let mut refs = Vec::with_capacity(keys.len());
        for handle in keys {
            let entry = self.entries.get(handle).ok_or(VaultError::HandleClosed)?;
            if !matches!(entry.usage, Usage::XgenK256 | Usage::XgenK512) {
                return Err(VaultError::HandleUsage);
            }
            refs.push(entry.bytes.as_slice());
        }
        GenCypher::new(refs[0], &refs[1..], SymmetricOptions {
            aad_static: Some(b"gen-cypher-desktop/file-key/v2"),
            ..Default::default()
        }).map_err(|_| VaultError::InvalidArgument)
    }

    /// Wrap a fresh 64-byte file key with all ordered XGEN handles.
    pub fn wrap_new_file_key(&self, keys: &[Handle], aad: &[u8]) -> Result<Vec<u8>> {
        let key = random_bytes(64)?;
        self.file_wrapper(keys)?.encode(&key, Some(aad)).map_err(|_| VaultError::Crypto)
    }

    /// Open an authenticated file envelope as a short-lived XGEN session.
    pub fn open_file_key(&self, keys: &[Handle], blob: &[u8], aad: &[u8]) -> Result<GenCypher> {
        bounded(blob, 16384)?;
        let key = Zeroizing::new(self.file_wrapper(keys)?.decode(blob, Some(aad))
            .map_err(|_| VaultError::Authentication)?);
        if key.len() != 64 {
            return Err(VaultError::Authentication);
        }
        GenCypher::new(&key, &[], Default::default()).map_err(|_| VaultError::Crypto)
    }

    /// GCSL v3, XChaCha20-Poly1305. See `PQ_API.md` for exact authenticated encoding.
    ///
    /// # Errors
    /// Rejects stale/wrong-usage handles, self-sealing, oversized AAD, or OS random failure.
    pub fn seal(&self, material: Handle, sealing_key: Handle, aad: &[u8]) -> Result<Vec<u8>> {
        bounded(aad, MAX_PUBLIC_INPUT)?;
        if material == sealing_key {
            return Err(VaultError::HandleUsage);
        }
        let key = self.material(sealing_key, Usage::SealingKey)?;
        let entry = self
            .entries
            .get(&material)
            .ok_or(VaultError::HandleClosed)?;
        let cipher = XChaCha20Poly1305::new_from_slice(key).map_err(|_| VaultError::Internal)?;
        let nonce = random_bytes(24)?;
        let mut plain = Zeroizing::new(Vec::with_capacity(64));
        plain.extend_from_slice(&entry.bytes);
        let mut header = SEAL_HEADER.to_vec();
        header[6] = entry.usage as u8;
        header.extend_from_slice(&nonce);
        let auth = seal_aad(&header, aad);
        let tag = cipher
            .encrypt_in_place_detached(XNonce::from_slice(&nonce), &auth, &mut plain)
            .map_err(|_| VaultError::Crypto)?;
        header.extend_from_slice(&plain);
        header.extend_from_slice(&tag);
        Ok(header)
    }
    /// Authenticate first, enforce expected usage, then allocate a fresh process-local handle.
    ///
    /// # Errors
    /// Rejects stale/wrong-usage sealing keys, limits, or any failed blob/type/AAD authentication.
    pub fn unseal(
        &mut self,
        blob: &[u8],
        sealing_key: Handle,
        aad: &[u8],
        expected: Usage,
    ) -> Result<Handle> {
        bounded(aad, MAX_PUBLIC_INPUT)?;
        let key = self.material(sealing_key, Usage::SealingKey)?;
        if blob.len() != 48 + expected.material_len() || blob.len() > MAX_SEALED_BYTES {
            return Err(VaultError::Authentication);
        }
        let mut header = *SEAL_HEADER;
        header[6] = expected as u8;
        if blob[..8] != header {
            return Err(VaultError::Authentication);
        }
        self.reserve(expected.material_len())?;
        let cipher = XChaCha20Poly1305::new_from_slice(key).map_err(|_| VaultError::Internal)?;
        let split = blob.len() - 16;
        let mut material = Zeroizing::new(blob[32..split].to_vec());
        cipher
            .decrypt_in_place_detached(
                XNonce::from_slice(&blob[8..32]),
                &seal_aad(&blob[..32], aad),
                &mut material,
                blob[split..].into(),
            )
            .map_err(|_| VaultError::Authentication)?;
        self.insert(expected, material)
    }
}

#[path = "vault_protocol.rs"]
mod protocol;

fn seal_aad(header: &[u8], aad: &[u8]) -> Vec<u8> {
    let mut auth = Vec::with_capacity(SEAL_DOMAIN.len() + 40 + aad.len());
    auth.extend_from_slice(SEAL_DOMAIN);
    auth.extend_from_slice(header);
    auth.extend_from_slice(&(aad.len() as u64).to_le_bytes());
    auth.extend_from_slice(aad);
    auth
}

#[cfg(test)]
#[path = "vault_tests.rs"]
mod tests;
