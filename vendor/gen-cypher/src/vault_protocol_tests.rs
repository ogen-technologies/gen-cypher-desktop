use super::*;
use sha3::Digest;

fn quiet_fixture() -> serde_json::Value {
    serde_json::from_str(include_str!("../tests/vectors/quiet-protocol.json")).unwrap()
}

fn fixture_bytes(value: &serde_json::Value, name: &str) -> Vec<u8> {
    hex::decode(value[name].as_str().unwrap()).unwrap()
}

fn matches_fixture(vault: &Vault, handle: Handle, fixture: &serde_json::Value, name: &str) {
    assert_eq!(
        vault.entries[&handle].bytes.as_slice(),
        fixture_bytes(&fixture["expected"], name)
    );
}

#[test]
#[allow(clippy::too_many_lines)] // Keep the complete, ordered Quiet key schedule together for review.
fn quiet_protocol_matches_independent_bc_fixture() {
    let fixture = quiet_fixture();
    let mut vault = Vault::default();
    let dh = vault
        .import_secret(
            Usage::SharedSecret,
            &mut fixture_bytes(&fixture["inputs"], "ecdh"),
        )
        .unwrap();
    let ss = vault
        .import_secret(
            Usage::SharedSecret,
            &mut fixture_bytes(&fixture["inputs"], "mlkem"),
        )
        .unwrap();
    let transcript = fixture_bytes(&fixture["inputs"], "transcript");
    let header = fixture_bytes(&fixture["inputs"], "header");
    let lp = KdfEncoding::LengthPrefixedBe32;
    let salt = Sha3_512::digest(b"quiet:ake:hybrid-key-schedule-salt:sha3-512:v1");
    let info = [
        b"quiet:ake:hybrid-root:hkdf-sha3-512:v1:".as_slice(),
        &transcript,
    ]
    .concat();
    let root = vault
        .derive_composed(
            KdfAlgorithm::HkdfSha3_512,
            &[
                KdfPart::Secret(dh),
                KdfPart::Secret(ss),
                KdfPart::Public(&transcript),
            ],
            lp,
            &salt,
            &info,
            Usage::KdfSecret,
        )
        .unwrap();
    matches_fixture(&vault, root, &fixture, "root");
    let mut expanded = Vec::new();
    for (purpose, usage, name) in [
        (
            b"conversation-primary".as_slice(),
            Usage::KdfSecret,
            "primary",
        ),
        (b"verification-exporter", Usage::SasKey, "exporter"),
        (b"control-authentication", Usage::MacKey, ""),
    ] {
        let output = vault
            .derive_composed(
                KdfAlgorithm::Blake3,
                &[
                    KdfPart::Secret(root),
                    KdfPart::Public(&transcript),
                    KdfPart::Public(purpose),
                ],
                lp,
                b"org.ogen.quiet 2026 hybrid-ake-purpose-expansion blake3 v1",
                b"",
                usage,
            )
            .unwrap();
        if !name.is_empty() {
            matches_fixture(&vault, output, &fixture, name);
        }
        expanded.push(output);
    }
    assert_eq!(
        vault.quiet_pairing_sas(expanded[1], &transcript).unwrap(),
        fixture["expected"]["sas"].as_str().unwrap()
    );
    assert_eq!(
        vault.quiet_fingerprint(expanded[0]).unwrap(),
        fixture_bytes(&fixture["expected"], "fingerprint")
    );
    assert_eq!(
        vault
            .mac_tag(
                expanded[2],
                &header,
                b"quiet:material-authentication:kmac256:v1",
                32
            )
            .unwrap(),
        fixture_bytes(&fixture["expected"], "mac")
    );
    let pair = vault
        .hkdf_pair(
            &[KdfPart::Secret(dh)],
            KdfEncoding::Concat,
            KdfSalt::Secret(root),
            b"quiet:triple-ratchet:classical-root-chain:hkdf-sha3-512:v1",
            [Usage::KdfSecret; 2],
        )
        .unwrap();
    let output = [
        vault.entries[&pair[0]].bytes.as_slice(),
        vault.entries[&pair[1]].bytes.as_slice(),
    ]
    .concat();
    assert_eq!(output, fixture_bytes(&fixture["expected"], "ratchetPair"));
    let pq = vault
        .derive_composed(
            KdfAlgorithm::Blake3,
            &[
                KdfPart::Secret(expanded[0]),
                KdfPart::Secret(ss),
                KdfPart::Public(&header),
            ],
            lp,
            b"org.ogen.quiet 2026 ml-kem-c2-message-key blake3 v1",
            b"",
            Usage::KdfSecret,
        )
        .unwrap();
    matches_fixture(&vault, pq, &fixture, "pqMessage");
    let hybrid = vault
        .derive_composed(
            KdfAlgorithm::Blake3,
            &[
                KdfPart::Secret(expanded[0]),
                KdfPart::Secret(pair[1]),
                KdfPart::Secret(pq),
                KdfPart::Public(&header),
            ],
            lp,
            b"org.ogen.quiet 2026 hybrid-message-xgen-k512 blake3 v1",
            b"",
            Usage::XgenK512,
        )
        .unwrap();
    matches_fixture(&vault, hybrid, &fixture, "hybridMessage");
    let cipher = vault
        .xgen(
            hybrid,
            SymmetricOptions {
                aad_static: Some(&header),
                ..Default::default()
            },
        )
        .unwrap();
    let ciphertext = cipher
        .encode(b"Quiet native protocol", Some(&transcript))
        .unwrap();
    assert_eq!(
        cipher.decode(&ciphertext, Some(&transcript)).unwrap(),
        b"Quiet native protocol"
    );
}

#[test]
fn quiet_password_kdf32_expansion_and_leading_zero_sas_match_vectors() {
    let mut vault = Vault::default();
    let secret = vault
        .import_secret(Usage::KdfSecret32, &mut (0..32).collect::<Vec<u8>>())
        .unwrap();
    let salt: Vec<u8> = (0xa0..0xb0).collect();
    let key = vault
        .derive_composed(
            KdfAlgorithm::Blake3,
            &[
                KdfPart::Secret(secret),
                KdfPart::Public(&salt),
                KdfPart::Public(b"pairing-qr-v3"),
            ],
            KdfEncoding::LengthPrefixedBe32,
            b"org.ogen.quiet 2026 password-xgen expansion blake3 v1",
            b"",
            Usage::XgenK512,
        )
        .unwrap();
    assert_eq!(
        hex::encode(&*vault.entries[&key].bytes),
        "7e0b060118cb03c638f121dfcd5bd6b510ae475cdbe461e164fa212adc3a29981467319fa9ec296c835de971ff1b6e291e34934a2db772bd7c6a585a705c02ee"
    );
    let fixture = quiet_fixture();
    let v = &fixture["leadingZeroSas"];
    let imported = vault
        .import_secret(Usage::KdfSecret, &mut fixture_bytes(v, "key"))
        .unwrap();
    let exporter = vault.bind_usage(imported, Usage::SasKey).unwrap();
    let sas = vault
        .quiet_pairing_sas(exporter, &fixture_bytes(v, "transcript"))
        .unwrap();
    assert_eq!(sas, v["expected"].as_str().unwrap());
    assert!(sas.starts_with('0'));
}

#[test]
#[ignore = "requires pinned BC 1.85.2; run android/scripts/test-pq-interop.sh"]
fn bc1852_quiet_frozen_protocol_vectors() {
    let fixture = quiet_fixture();
    let inputs: Vec<_> = ["ecdh", "mlkem", "transcript", "header"]
        .map(|n| fixture_bytes(&fixture["inputs"], n))
        .into();
    let refs: Vec<_> = inputs.iter().map(Vec::as_slice).collect();
    let result = bc("quiet-schedule", &refs);
    for (index, name) in [
        "root",
        "primary",
        "exporter",
        "sas",
        "fingerprint",
        "ratchetPair",
        "mac",
        "pqMessage",
        "hybridMessage",
    ]
    .into_iter()
    .enumerate()
    {
        let expected = if name == "sas" {
            fixture["expected"][name]
                .as_str()
                .unwrap()
                .as_bytes()
                .to_vec()
        } else {
            fixture_bytes(&fixture["expected"], name)
        };
        assert_eq!(result[index], expected);
    }
    let mut vault = Vault::default();
    let secret = vault
        .import_secret(Usage::KdfSecret, &mut [0x77; 64])
        .unwrap();
    let mac = vault.bind_usage(secret, Usage::MacKey).unwrap();
    for length in [16, 32, 64, 128] {
        let expected = bc(
            "kmac",
            &[
                &[0x77; 64],
                b"header",
                b"public MAC",
                length.to_string().as_bytes(),
            ],
        );
        assert_eq!(
            vault
                .mac_tag(mac, b"header", b"public MAC", length)
                .unwrap(),
            expected[0]
        );
    }
}

#[test]
fn usage_binding_preserves_bytes_and_cannot_escalate_terminal_keys() {
    let mut vault = Vault::default();
    let source = vault.import_secret(Usage::KdfSecret, &mut [4; 64]).unwrap();
    let mac = vault.bind_usage(source, Usage::MacKey).unwrap();
    assert_eq!(vault.entries[&source].bytes, vault.entries[&mac].bytes);
    assert_ne!(source, mac);
    assert!(matches!(
        vault.bind_usage(mac, Usage::KdfSecret),
        Err(VaultError::HandleUsage)
    ));
    assert!(matches!(
        vault.bind_usage(source, Usage::MlDsa65Private),
        Err(VaultError::HandleUsage)
    ));
    assert!(matches!(
        vault.bind_usage(source, Usage::SealingKey),
        Err(VaultError::HandleUsage)
    ));
    let root = vault
        .import_secret(Usage::KdfSecret32, &mut [5; 32])
        .unwrap();
    let sealing = vault.bind_usage(root, Usage::SealingKey).unwrap();
    assert_eq!(vault.entries[&root].bytes, vault.entries[&sealing].bytes);
    vault.destroy(source).unwrap();
    assert!(vault.mac_tag(mac, b"still owned", b"test", 32).is_ok());
    assert!(matches!(
        vault.bind_usage(source, Usage::MacKey),
        Err(VaultError::HandleClosed)
    ));
}

#[test]
fn public_outputs_enforce_usage_lengths_and_authentication() {
    let mut vault = Vault::default();
    let source = vault.import_secret(Usage::KdfSecret, &mut [9; 64]).unwrap();
    let mac = vault
        .blake3_derive_key(&[source], "test MAC key 64", Usage::MacKey)
        .unwrap();
    let sas = vault
        .blake3_derive_key(&[source], "test SAS key 64", Usage::SasKey)
        .unwrap();
    for length in [16, 32, 64, 128] {
        let mut tag = vault.mac_tag(mac, b"message", b"test", length).unwrap();
        assert_eq!(tag.len(), length);
        assert!(vault.verify_mac(mac, b"message", b"test", &tag).unwrap());
        assert!(!vault.verify_mac(mac, b"message", b"other", &tag).unwrap());
        assert!(!vault.verify_mac(mac, b"changed", b"test", &tag).unwrap());
        tag[length - 1] ^= 1;
        assert!(!vault.verify_mac(mac, b"message", b"test", &tag).unwrap());
    }
    for length in [0, 15, 129] {
        assert!(vault.mac_tag(mac, b"", b"", length).is_err());
    }
    assert!(
        vault
            .mac_tag(mac, &vec![0; MAX_MESSAGE + 1], b"", 32)
            .is_err()
    );
    assert!(
        vault
            .mac_tag(mac, b"", &vec![0; MAX_PUBLIC_INPUT + 1], 32)
            .is_err()
    );
    assert!(matches!(
        vault.mac_tag(source, b"", b"", 32),
        Err(VaultError::HandleUsage)
    ));
    assert!(matches!(
        vault.mac_tag(sas, b"", b"", 32),
        Err(VaultError::HandleUsage)
    ));
    assert!(matches!(
        vault.hkdf_sha3_512(&[mac], b"", b"", Usage::KdfSecret),
        Err(VaultError::HandleUsage)
    ));
    assert!(matches!(
        vault.quiet_pairing_sas(mac, &[1; 32]),
        Err(VaultError::HandleUsage)
    ));
    assert!(vault.quiet_pairing_sas(sas, &[1; 31]).is_err());
    let displayed = vault.quiet_pairing_sas(sas, &[1; 32]).unwrap();
    assert_eq!(displayed.len(), 6);
    assert!(displayed.bytes().all(|b| b.is_ascii_digit()));
    assert_eq!(vault.quiet_fingerprint(source).unwrap().len(), 32);
    assert!(matches!(
        vault.quiet_fingerprint(mac),
        Err(VaultError::HandleUsage)
    ));
    vault.destroy(mac).unwrap();
    assert!(matches!(
        vault.mac_tag(mac, b"", b"", 32),
        Err(VaultError::HandleClosed)
    ));
    vault.destroy(sas).unwrap();
    assert!(matches!(
        vault.quiet_pairing_sas(sas, &[1; 32]),
        Err(VaultError::HandleClosed)
    ));
}

#[test]
fn hkdf_pair_is_atomic_under_limits_and_validates_secret_salt() {
    let mut vault = Vault::default();
    let secret = vault
        .import_secret(Usage::SharedSecret, &mut [1; 32])
        .unwrap();
    let salt = vault.import_secret(Usage::KdfSecret, &mut [2; 64]).unwrap();
    let parts = [KdfPart::Secret(secret)];
    let types = [Usage::KdfSecret, Usage::KdfSecret];
    let out = vault
        .hkdf_pair(
            &parts,
            KdfEncoding::Concat,
            KdfSalt::Secret(salt),
            b"info",
            types,
        )
        .unwrap();
    let same = vault
        .hkdf_with_salt(
            &parts,
            KdfEncoding::Concat,
            KdfSalt::Public(&[2; 64]),
            b"info",
            Usage::KdfSecret,
        )
        .unwrap();
    assert_eq!(
        vault.material(out[0], Usage::KdfSecret).unwrap(),
        vault.material(same, Usage::KdfSecret).unwrap()
    );
    assert_ne!(
        vault.material(out[0], Usage::KdfSecret).unwrap(),
        vault.material(out[1], Usage::KdfSecret).unwrap()
    );
    let private = vault.generate(Usage::MlDsa65Private).unwrap();
    assert!(
        vault
            .hkdf_pair(
                &parts,
                KdfEncoding::Concat,
                KdfSalt::Secret(private),
                b"",
                types
            )
            .is_err()
    );
    assert!(
        vault
            .hkdf_pair(
                &parts,
                KdfEncoding::Concat,
                KdfSalt::Secret(salt),
                b"",
                [Usage::KdfSecret, Usage::MlDsa65Private]
            )
            .is_err()
    );
    vault.destroy(salt).unwrap();
    assert!(matches!(
        vault.hkdf_pair(
            &parts,
            KdfEncoding::Concat,
            KdfSalt::Secret(salt),
            b"",
            types
        ),
        Err(VaultError::HandleClosed)
    ));
    while vault.entries.len() < MAX_HANDLES - 1 {
        vault.generate(Usage::KdfSecret32).unwrap();
    }
    let before = (vault.entries.len(), vault.secret_bytes);
    assert!(matches!(
        vault.hkdf_pair(
            &parts,
            KdfEncoding::Concat,
            KdfSalt::Public(b"salt"),
            b"",
            types
        ),
        Err(VaultError::Limit)
    ));
    assert_eq!((vault.entries.len(), vault.secret_bytes), before);
}

#[test]
fn big_endian_framing_is_explicit_and_preserves_field_boundaries() {
    let mut vault = Vault::default();
    let secret = vault
        .import_secret(Usage::KdfSecret32, &mut [3; 32])
        .unwrap();
    let parts = [
        KdfPart::Secret(secret),
        KdfPart::Public(b"ab"),
        KdfPart::Public(b"c"),
        KdfPart::Public(b""),
    ];
    let other = [
        KdfPart::Secret(secret),
        KdfPart::Public(b"a"),
        KdfPart::Public(b"bc"),
        KdfPart::Public(b""),
    ];
    assert_eq!(
        vault.compose(&parts, KdfEncoding::Concat).unwrap(),
        vault.compose(&other, KdfEncoding::Concat).unwrap()
    );
    assert_ne!(
        vault
            .compose(&parts, KdfEncoding::LengthPrefixedBe32)
            .unwrap(),
        vault
            .compose(&other, KdfEncoding::LengthPrefixedBe32)
            .unwrap()
    );
    let expected = [
        &32_u32.to_be_bytes()[..],
        &[3; 32],
        &2_u32.to_be_bytes(),
        b"ab",
        &1_u32.to_be_bytes(),
        b"c",
        &0_u32.to_be_bytes(),
    ]
    .concat();
    assert_eq!(
        vault
            .compose(&parts, KdfEncoding::LengthPrefixedBe32)
            .unwrap()
            .as_slice(),
        expected
    );
}
