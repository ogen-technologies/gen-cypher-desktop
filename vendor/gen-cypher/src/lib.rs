//! Native Rust implementation of the Gen Cypher wire formats.

mod algebraic_sbox;
mod codec;
mod diagonal_shift;
mod error;
mod feistel_diffusion;
mod file;
mod gf256;
mod oblivious_shuffle;
#[cfg(feature = "legacy-interop")]
mod post_quantum;
mod primitives;
mod rotate_diffusion;
mod round_schedule;
mod symmetric;
pub mod vault;
mod work;

pub use codec::{
    BinaryFormat, PlaintextFormat, decode_binary_text, decode_plaintext_text, encode_binary_text,
    encode_plaintext_text,
};
pub use error::{Error, Result};
pub use file::{DecodeFormat, FileCipher, FileOptions, FileStats};
#[cfg(feature = "legacy-interop")]
pub use post_quantum::{
    PostQuantumKeyPair, PostQuantumSuite, WrappedKeyInfo, generate_post_quantum_key_pair,
    inspect_wrapped_key, post_quantum_public_key_commit, unwrap_symmetric_key, wrap_symmetric_key,
};
pub use symmetric::{GenCypher, SymmetricOptions};

/// Symmetric envelope format version implemented by the JavaScript v3 suite.
pub const VERSION: u8 = 0x03;
/// Symmetric suite identifier implemented by the JavaScript v3 suite.
pub const SUITE_ID: u16 = 0x0309;
// Cryptographic parameter, never a caller-controlled execution option.
// Changing it requires a new suite identifier and wire vectors.
pub(crate) const MIN_ROUNDS: usize = 6;
pub(crate) const MAX_ROUNDS: usize = 9;
