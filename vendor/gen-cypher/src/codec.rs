use base64::{Engine as _, engine::general_purpose::STANDARD};

use crate::{Error, Result};

const MAX_INPUT_LEN: usize = 16 * 1024 * 1024;

/// String formats accepted for plaintext, matching the JavaScript API.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum PlaintextFormat {
    #[default]
    Utf8,
    Utf16Le,
    Hex,
    Base64,
}

/// Text encodings accepted for binary envelopes.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum BinaryFormat {
    Hex,
    #[default]
    Base64,
}

/// Parses a plaintext string exactly as the selected JavaScript `formatInput`.
///
/// # Errors
///
/// Returns an error for malformed encoded text or input beyond the 16 MiB API limit.
pub fn decode_plaintext_text(input: &str, format: PlaintextFormat) -> Result<Vec<u8>> {
    let output = match format {
        PlaintextFormat::Utf8 => input.as_bytes().to_vec(),
        PlaintextFormat::Utf16Le => input
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect::<Vec<_>>(),
        PlaintextFormat::Hex => decode_hex(input, MAX_INPUT_LEN)?,
        PlaintextFormat::Base64 => decode_base64(input, MAX_INPUT_LEN)?,
    };
    if output.len() > MAX_INPUT_LEN {
        return Err(Error::Limit("plaintext text exceeds 16 MiB"));
    }
    Ok(output)
}

/// Formats plaintext bytes like JavaScript `decode()` for its `formatInput`.
#[must_use]
pub fn encode_plaintext_text(input: &[u8], format: PlaintextFormat) -> String {
    match format {
        PlaintextFormat::Utf8 => String::from_utf8_lossy(input).into_owned(),
        PlaintextFormat::Utf16Le => decode_utf16le_lossy(input),
        PlaintextFormat::Hex => hex::encode(input),
        PlaintextFormat::Base64 => STANDARD.encode(input),
    }
}

/// Parses a canonical hex/Base64 ciphertext string.
///
/// # Errors
///
/// Returns an error for malformed encoded text or output beyond the 16 MiB API limit.
pub fn decode_binary_text(input: &str, format: BinaryFormat) -> Result<Vec<u8>> {
    match format {
        BinaryFormat::Hex => decode_hex(input, MAX_INPUT_LEN),
        BinaryFormat::Base64 => decode_base64(input, MAX_INPUT_LEN),
    }
}

/// Formats a binary envelope as lowercase hex or padded standard Base64.
#[must_use]
pub fn encode_binary_text(input: &[u8], format: BinaryFormat) -> String {
    match format {
        BinaryFormat::Hex => hex::encode(input),
        BinaryFormat::Base64 => STANDARD.encode(input),
    }
}

fn decode_hex(input: &str, maximum: usize) -> Result<Vec<u8>> {
    if input.len() > maximum.saturating_mul(2).saturating_add(1024) {
        return Err(Error::Limit("hex input too large"));
    }
    let compact: String = input
        .chars()
        .filter(|character| !character.is_whitespace())
        .collect();
    if compact.len() % 2 != 0 {
        return Err(Error::InvalidFormat("invalid hex length"));
    }
    if !compact.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(Error::InvalidFormat("invalid hex characters"));
    }
    if compact.len() / 2 > maximum {
        return Err(Error::Limit("decoded hex exceeds limit"));
    }
    hex::decode(compact).map_err(|_| Error::InvalidFormat("invalid hex"))
}

fn decode_base64(input: &str, maximum: usize) -> Result<Vec<u8>> {
    let maximum_encoded_length = maximum.div_ceil(3).saturating_mul(4);
    if input.len() > maximum_encoded_length.saturating_add(4096) {
        return Err(Error::Limit("Base64 input too large"));
    }
    let compact: String = input
        .chars()
        .filter(|character| !character.is_whitespace())
        .map(|character| match character {
            '-' => '+',
            '_' => '/',
            other => other,
        })
        .collect();
    if compact.len() % 4 != 0 {
        return Err(Error::InvalidFormat("invalid Base64 length"));
    }
    let decoded = STANDARD
        .decode(compact)
        .map_err(|_| Error::InvalidFormat("invalid or non-canonical Base64"))?;
    if decoded.len() > maximum {
        return Err(Error::Limit("decoded Base64 exceeds limit"));
    }
    Ok(decoded)
}

fn decode_utf16le_lossy(input: &[u8]) -> String {
    let mut units: Vec<u16> = input
        .chunks_exact(2)
        .map(|chunk| u16::from_le_bytes([chunk[0], chunk[1]]))
        .collect();
    let had_trailing_byte = input.len() % 2 != 0;
    let mut output = String::from_utf16_lossy(&units);
    units.fill(0);
    if had_trailing_byte {
        output.push('\u{fffd}');
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codecs_match_expected_wire_forms() {
        let bytes = [0, 1, 2, 253, 254, 255];
        assert_eq!(
            encode_binary_text(&bytes, BinaryFormat::Hex),
            "000102fdfeff"
        );
        assert_eq!(encode_binary_text(&bytes, BinaryFormat::Base64), "AAEC/f7/");
        assert_eq!(
            decode_binary_text("AAEC_f7_", BinaryFormat::Base64).unwrap(),
            bytes
        );
        assert_eq!(
            decode_plaintext_text("A😀", PlaintextFormat::Utf16Le).unwrap(),
            [65, 0, 61, 216, 0, 222]
        );
    }
}
