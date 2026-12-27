use super::*;

#[test]
fn inbound_secrets_are_wiped_on_success_and_every_error_path() {
    let mut vault = Vault::default();
    for usage in [Usage::SharedSecret, Usage::KdfSecret, Usage::KdfSecret32] {
        let mut input = vec![0x5a; usage.material_len()];
        let handle = vault.import_secret(usage, &mut input).unwrap();
        assert!(input.iter().all(|b| *b == 0));
        assert_eq!(
            vault.material(handle, usage).unwrap(),
            vec![0x5a; usage.material_len()]
        );
    }
    let before = vault.entries.len();
    for (usage, mut input) in [
        (Usage::SharedSecret, vec![0; 32]),
        (Usage::SharedSecret, vec![7; 31]),
        (Usage::KdfSecret, vec![7; 65]),
        (Usage::MlDsa65Private, vec![7; 32]),
        (Usage::XgenK512, vec![7; 64]),
    ] {
        assert!(vault.import_secret(usage, &mut input).is_err());
        assert!(input.iter().all(|b| *b == 0));
        assert_eq!(vault.entries.len(), before);
    }
    while vault.entries.len() < MAX_HANDLES {
        vault.generate(Usage::KdfSecret).unwrap();
    }
    let mut input = [7; 32];
    assert!(matches!(
        vault.import_secret(Usage::SharedSecret, &mut input),
        Err(VaultError::Limit)
    ));
    assert_eq!(input, [0; 32]);
}

#[test]
fn composed_inputs_bind_order_and_public_fields() {
    let mut vault = Vault::default();
    let first = vault
        .import_secret(Usage::SharedSecret, &mut [1; 32])
        .unwrap();
    let second = vault.import_secret(Usage::KdfSecret, &mut [2; 64]).unwrap();
    let parts = [
        KdfPart::Public(b"header"),
        KdfPart::Secret(first),
        KdfPart::Public(b"transcript"),
        KdfPart::Secret(second),
    ];
    let expected = [b"header".as_slice(), &[1; 32], b"transcript", &[2; 64]].concat();
    assert_eq!(
        vault
            .compose(&parts, KdfEncoding::Concat)
            .unwrap()
            .as_slice(),
        expected
    );
    for algorithm in [
        KdfAlgorithm::HkdfSha3_512,
        KdfAlgorithm::Kmac256,
        KdfAlgorithm::Blake3,
    ] {
        let key = vault
            .derive_composed(
                algorithm,
                &parts,
                KdfEncoding::Concat,
                b"domain",
                b"",
                Usage::XgenK512,
            )
            .unwrap();
        for wrong in [
            [
                KdfPart::Public(b"Header"),
                KdfPart::Secret(first),
                KdfPart::Public(b"transcript"),
                KdfPart::Secret(second),
            ],
            [
                KdfPart::Public(b"header"),
                KdfPart::Secret(first),
                KdfPart::Public(b"Transcript"),
                KdfPart::Secret(second),
            ],
            [
                KdfPart::Public(b"header"),
                KdfPart::Secret(second),
                KdfPart::Public(b"transcript"),
                KdfPart::Secret(first),
            ],
        ] {
            let changed = vault
                .derive_composed(
                    algorithm,
                    &wrong,
                    KdfEncoding::Concat,
                    b"domain",
                    b"",
                    Usage::XgenK512,
                )
                .unwrap();
            assert_ne!(
                vault.material(key, Usage::XgenK512).unwrap(),
                vault.material(changed, Usage::XgenK512).unwrap()
            );
        }
    }
}

#[test]
fn composed_input_limits_and_stale_handles() {
    let mut vault = Vault::default();
    let first = vault
        .import_secret(Usage::SharedSecret, &mut [1; 32])
        .unwrap();
    let parts = [KdfPart::Secret(first)];
    assert!(
        vault
            .compose(&[KdfPart::Public(b"public only")], KdfEncoding::Concat)
            .is_err()
    );
    let too_many: Vec<_> = (0..17).map(|_| KdfPart::Secret(first)).collect();
    assert!(vault.compose(&too_many, KdfEncoding::Concat).is_err());
    let too_many: Vec<_> = (0..33).map(|_| KdfPart::Secret(first)).collect();
    assert!(vault.compose(&too_many, KdfEncoding::Concat).is_err());
    let public = vec![0; MAX_PUBLIC_INPUT];
    assert!(
        vault
            .compose(
                &[
                    KdfPart::Secret(first),
                    KdfPart::Public(&public),
                    KdfPart::Public(b"extra")
                ],
                KdfEncoding::Concat
            )
            .is_err()
    );
    let private = vault.generate(Usage::MlDsa65Private).unwrap();
    assert!(matches!(
        vault.compose(&[KdfPart::Secret(private)], KdfEncoding::Concat),
        Err(VaultError::HandleUsage)
    ));
    vault.destroy(first).unwrap();
    assert!(matches!(
        vault.compose(&parts, KdfEncoding::Concat),
        Err(VaultError::HandleClosed)
    ));
}

#[test]
fn handles_are_usage_checked_revoked_and_never_reused() {
    let mut vault = Vault::default();
    let kem = vault.generate(Usage::MlKem768Private).unwrap();
    assert!(matches!(
        vault.sign(kem, b"", b""),
        Err(VaultError::HandleUsage)
    ));
    assert!(matches!(
        vault.hkdf_sha3_512(&[kem], b"", b"", Usage::XgenK512),
        Err(VaultError::HandleUsage)
    ));
    assert!(matches!(
        vault.public_key(kem, Usage::SealingKey),
        Err(VaultError::HandleUsage)
    ));
    vault.destroy(kem).unwrap();
    assert!(matches!(
        vault.public_key(kem, Usage::MlKem768Private),
        Err(VaultError::HandleClosed)
    ));
    assert!(matches!(vault.destroy(kem), Err(VaultError::HandleClosed)));
    let mut other = Vault::default();
    assert_ne!(other.generate(Usage::MlKem768Private).unwrap(), kem);
    assert!(matches!(
        other.public_key(kem, Usage::MlKem768Private),
        Err(VaultError::HandleClosed)
    ));
    assert_eq!(vault.secret_bytes, 0);
}

#[test]
fn storage_and_input_limits_are_enforced_and_reclaimed() {
    let mut vault = Vault::default();
    for _ in 0..MAX_HANDLES {
        vault.generate(Usage::KdfSecret).unwrap();
    }
    assert_eq!(vault.secret_bytes, MAX_SECRET_BYTES);
    assert!(matches!(
        vault.generate(Usage::KdfSecret),
        Err(VaultError::Limit)
    ));
    let h = *vault.entries.keys().next().unwrap();
    vault.destroy(h).unwrap();
    let h = vault.generate(Usage::KdfSecret).unwrap();
    assert!(
        vault
            .hkdf_sha3_512(&[h; 17], b"", b"", Usage::XgenK512)
            .is_err()
    );
    assert!(
        vault
            .kmac256(&[h], &vec![0; MAX_PUBLIC_INPUT + 1], b"", Usage::XgenK512)
            .is_err()
    );
    assert_eq!(vault.entries.len(), MAX_HANDLES);
}

#[test]
fn kem_secret_reaches_xgen_and_implicit_rejection_preserves_fips() {
    let mut vault = Vault::default();
    let private = vault.generate(Usage::MlKem768Private).unwrap();
    let public = vault.public_key(private, Usage::MlKem768Private).unwrap();
    Vault::validate_ml_kem_public_key(&public).unwrap();
    let (mut ct, sender) = vault.encapsulate(&public).unwrap();
    let receiver = vault.decapsulate(private, &ct).unwrap();
    let send = vault
        .hkdf_sha3_512(&[sender], b"salt", b"Quiet test K512", Usage::XgenK512)
        .unwrap();
    let recv = vault
        .hkdf_sha3_512(&[receiver], b"salt", b"Quiet test K512", Usage::XgenK512)
        .unwrap();
    let options = SymmetricOptions {
        aad_static: Some(b"static"),
        ..Default::default()
    };
    let sending = vault.xgen(send, options).unwrap();
    let receiving = vault.xgen(recv, options).unwrap();
    let ct_message = sending.encode(b"Quiet", Some(b"dynamic")).unwrap();
    assert_eq!(
        receiving.decode(&ct_message, Some(b"dynamic")).unwrap(),
        b"Quiet"
    );
    assert!(receiving.decode(&ct_message, Some(b"wrong")).is_err());
    assert!(
        vault
            .xgen(recv, SymmetricOptions::default())
            .unwrap()
            .decode(&ct_message, Some(b"dynamic"))
            .is_err()
    );
    ct[20] ^= 1;
    let rejected = vault.decapsulate(private, &ct).unwrap();
    assert_ne!(
        vault.material(rejected, Usage::SharedSecret).unwrap(),
        vault.material(sender, Usage::SharedSecret).unwrap()
    );
    assert!(vault.decapsulate(private, &ct[..1087]).is_err());
    let mut invalid = public.clone();
    invalid[..3].fill(255);
    assert!(Vault::validate_ml_kem_public_key(&invalid).is_err());
    vault.destroy(send).unwrap();
    assert!(
        sending
            .encode(b"session owns derived schedule", None)
            .is_ok()
    );
}

#[test]
fn pure_signatures_randomize_and_bind_message_key_and_context() {
    let mut vault = Vault::default();
    let key = vault.generate(Usage::MlDsa65Private).unwrap();
    let pk = vault.public_key(key, Usage::MlDsa65Private).unwrap();
    for ctx in [vec![], vec![0xa5; 255]] {
        let first = vault.sign(key, b"Quiet", &ctx).unwrap();
        assert_eq!(first.len(), 3309);
        assert_ne!(first, vault.sign(key, b"Quiet", &ctx).unwrap());
        assert!(Vault::verify(&pk, b"Quiet", &ctx, &first).unwrap());
        assert!(!Vault::verify(&pk, b"quiet", &ctx, &first).unwrap());
        assert!(!Vault::verify(&pk, b"Quiet", b"wrong", &first).unwrap());
        assert!(!Vault::verify(&pk, b"Quiet", &ctx, &first[..3308]).unwrap());
    }
    assert!(vault.sign(key, b"", &[0; 256]).is_err());
    assert!(Vault::verify(&pk[..1951], b"", b"", b"").is_err());
}

#[test]
fn all_material_types_seal_restore_and_authenticate_every_byte() {
    let mut vault = Vault::default();
    let root = vault.import_recovery_key(&[0xa7; 32]).unwrap();
    for usage in [
        Usage::MlKem768Private,
        Usage::MlDsa65Private,
        Usage::SharedSecret,
        Usage::KdfSecret,
        Usage::XgenK512,
        Usage::SealingKey,
        Usage::KdfSecret32,
        Usage::MacKey,
        Usage::SasKey,
    ] {
        let material = vault
            .insert(usage, random_bytes(usage.material_len()).unwrap())
            .unwrap();
        let blob = vault
            .seal(material, root, b"account|purpose|revision")
            .unwrap();
        assert_ne!(
            blob,
            vault
                .seal(material, root, b"account|purpose|revision")
                .unwrap()
        );
        assert!(blob.len() <= MAX_SEALED_BYTES);
        let restored = vault
            .unseal(&blob, root, b"account|purpose|revision", usage)
            .unwrap();
        assert_ne!(material, restored);
        assert_eq!(
            vault.material(material, usage).unwrap(),
            vault.material(restored, usage).unwrap()
        );
        let before = vault.entries.len();
        for index in 0..blob.len() {
            let mut tampered = blob.clone();
            tampered[index] ^= 1;
            assert!(matches!(
                vault.unseal(&tampered, root, b"account|purpose|revision", usage),
                Err(VaultError::Authentication)
            ));
        }
        assert!(vault.unseal(&blob, root, b"other account", usage).is_err());
        let wrong = if usage == Usage::KdfSecret {
            Usage::XgenK512
        } else {
            Usage::KdfSecret
        };
        assert!(
            vault
                .unseal(&blob, root, b"account|purpose|revision", wrong)
                .is_err()
        );
        assert_eq!(before, vault.entries.len());
        vault.destroy(material).unwrap();
        vault.destroy(restored).unwrap();
    }
}

fn bc(operation: &str, inputs: &[&[u8]]) -> Vec<Vec<u8>> {
    use base64::{Engine, engine::general_purpose::STANDARD};
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    let classpath =
        std::env::var("GEN_CYPHER_BC_CLASSPATH").expect("run android/scripts/test-pq-interop.sh");
    let mut child = Command::new("java")
        .args(["-cp", &classpath, "BcInterop", operation])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    for input in inputs {
        writeln!(stdin, "{}", STANDARD.encode(input)).unwrap();
    }
    drop(stdin);
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|line| STANDARD.decode(line).unwrap())
        .collect()
}

#[test]
#[ignore = "requires pinned BC 1.85.2; run android/scripts/test-pq-interop.sh"]
fn bc1852_bidirectional_pq_and_three_kdfs() {
    let mut vault = Vault::default();
    // BC key generation -> native seed reconstruction, public export, decapsulation.
    let bc_key = bc("kem-keygen", &[]);
    let imported = vault
        .insert(Usage::MlKem768Private, Zeroizing::new(bc_key[0].clone()))
        .unwrap();
    assert_eq!(
        vault.public_key(imported, Usage::MlKem768Private).unwrap(),
        bc_key[1]
    );
    let (ct, secret) = vault.encapsulate(&bc_key[1]).unwrap();
    assert_eq!(
        bc("kem-decap", &[&bc_key[0], &ct])[0],
        vault.material(secret, Usage::SharedSecret).unwrap()
    );
    // Rust key generation -> BC encapsulation -> Rust decapsulation.
    let native = vault.generate(Usage::MlKem768Private).unwrap();
    let pk = vault.public_key(native, Usage::MlKem768Private).unwrap();
    let encapsulated = bc("kem-encap", &[&pk]);
    let native_ss = vault.decapsulate(native, &encapsulated[0]).unwrap();
    assert_eq!(
        encapsulated[1],
        vault.material(native_ss, Usage::SharedSecret).unwrap()
    );
    let bc_dsa = bc("dsa-keygen", &[]);
    let imported = vault
        .insert(Usage::MlDsa65Private, Zeroizing::new(bc_dsa[0].clone()))
        .unwrap();
    assert_eq!(
        vault.public_key(imported, Usage::MlDsa65Private).unwrap(),
        bc_dsa[1]
    );
    let native = vault.generate(Usage::MlDsa65Private).unwrap();
    let native_pk = vault.public_key(native, Usage::MlDsa65Private).unwrap();
    for ctx in [vec![], vec![0x9b; 255]] {
        let msg = b"Quiet pure ML-DSA interop";
        let sig = bc("dsa-sign", &[&bc_dsa[0], msg, &ctx]);
        assert!(Vault::verify(&bc_dsa[1], msg, &ctx, &sig[0]).unwrap());
        let sig = vault.sign(native, msg, &ctx).unwrap();
        assert_eq!(bc("dsa-verify", &[&native_pk, msg, &ctx, &sig])[0], b"true");
        let mut wrong = sig.clone();
        wrong[300] ^= 1;
        assert_eq!(
            bc("dsa-verify", &[&native_pk, msg, &ctx, &wrong])[0],
            b"false"
        );
    }
    // Compare combined native-only secrets against the independent BC KDFs.
    let handles = [secret, native_ss];
    let input = vault.ikm(&handles).unwrap();
    for usage in [Usage::SealingKey, Usage::KdfSecret, Usage::XgenK512] {
        let len = usage.material_len().to_string();
        let hk = vault
            .hkdf_sha3_512(&handles, b"salt", b"info", usage)
            .unwrap();
        assert_eq!(
            bc("hkdf", &[&input, b"salt", b"info", len.as_bytes()])[0],
            vault.material(hk, usage).unwrap()
        );
        let km = vault
            .kmac256(&handles, b"message", b"custom", usage)
            .unwrap();
        assert_eq!(
            bc("kmac", &[&input, b"message", b"custom", len.as_bytes()])[0],
            vault.material(km, usage).unwrap()
        );
        let bl = vault
            .blake3_derive_key(&handles, "Quiet test 2026 K512", usage)
            .unwrap();
        assert_eq!(
            bc("blake3", &[&input, b"Quiet test 2026 K512", len.as_bytes()])[0],
            vault.material(bl, usage).unwrap()
        );
    }
}

#[test]
#[ignore = "requires pinned BC 1.85.2; run android/scripts/test-pq-interop.sh"]
fn bc1852_composed_derivations() {
    let mut vault = Vault::default();
    let secret = vault
        .import_secret(Usage::SharedSecret, &mut [1; 32])
        .unwrap();
    let native_ss = vault
        .import_secret(Usage::SharedSecret, &mut [2; 32])
        .unwrap();
    for usage in [Usage::SealingKey, Usage::KdfSecret, Usage::XgenK512] {
        let len = usage.material_len().to_string();
        let parts = [
            KdfPart::Public(b"header"),
            KdfPart::Secret(secret),
            KdfPart::Public(b"transcript"),
            KdfPart::Secret(native_ss),
        ];
        let composed = [
            b"header".as_slice(),
            vault.material(secret, Usage::SharedSecret).unwrap(),
            b"transcript",
            vault.material(native_ss, Usage::SharedSecret).unwrap(),
        ]
        .concat();
        for (algorithm, op, first, second) in [
            (
                KdfAlgorithm::HkdfSha3_512,
                "hkdf",
                b"salt".as_slice(),
                b"info".as_slice(),
            ),
            (KdfAlgorithm::Kmac256, "kmac", b"message", b"custom"),
            (
                KdfAlgorithm::Blake3,
                "blake3",
                b"test protocol composition",
                b"",
            ),
        ] {
            let handle = vault
                .derive_composed(algorithm, &parts, KdfEncoding::Concat, first, second, usage)
                .unwrap();
            let mut args = vec![composed.as_slice(), first];
            if op != "blake3" {
                args.push(second);
            }
            args.push(len.as_bytes());
            assert_eq!(bc(op, &args)[0], vault.material(handle, usage).unwrap());
        }
    }
}

#[path = "vault_protocol_tests.rs"]
mod protocol_tests;
