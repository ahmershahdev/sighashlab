use sha2::{Digest, Sha256};
use sighashlab::{
    parse_transaction, parse_transaction_with_layout, sighash, FieldKind, ParseError, Transaction,
    TxOut, WireField,
};

fn sample() -> Vec<u8> {
    let mut bytes = vec![2, 0, 0, 0, 0, 1, 2];
    for seed in [17, 34] {
        bytes.extend([seed; 32]);
        bytes.extend([1, 0, 0, 0, 0, 0xfe, 0xff, 0xff, 0xff]);
    }
    bytes.push(2);
    for value in [50_000u64, 25_000] {
        bytes.extend(value.to_le_bytes());
        bytes.extend([1, 0x51]);
    }
    bytes.extend([1, 2, 0xab, 0xcd, 0, 17, 0, 0, 0]);
    bytes
}

fn has_field(
    details: &sighash::SignatureHash,
    fields: &[WireField],
    kind: FieldKind,
    index: Option<usize>,
) -> bool {
    details.commits_to(
        fields
            .iter()
            .find(|field| field.kind == kind && field.index == index)
            .unwrap(),
    )
}

fn prevouts(tx: &Transaction) -> Vec<TxOut> {
    tx.inputs
        .iter()
        .map(|_| TxOut {
            value: 75_000,
            script_pubkey: vec![0x51],
        })
        .collect()
}

#[test]
fn byte_ranges_reconstruct_every_wire_byte_and_keep_empty_scripts() {
    let bytes = sample();
    let (decoded, layout) = parse_transaction_with_layout(&bytes).unwrap();
    assert_eq!(decoded, parse_transaction(&bytes).unwrap());
    assert!(!layout.truncated);
    assert_eq!(layout.fields.first().unwrap().kind, FieldKind::Version);
    assert_eq!(layout.fields.last().unwrap().kind, FieldKind::LockTime);
    let mut end = 0;
    for field in &layout.fields {
        assert_eq!(field.start, end);
        assert!(field.end >= field.start);
        end = field.end;
    }
    assert_eq!(end, bytes.len());
    let script = layout
        .fields
        .iter()
        .find(|field| field.kind == FieldKind::ScriptSig)
        .unwrap();
    assert_eq!(script.start, script.end);
    let witness = layout
        .fields
        .iter()
        .find(|field| field.kind == FieldKind::WitnessItem)
        .unwrap();
    assert_eq!((witness.index, witness.item), (Some(0), Some(0)));
    assert_eq!(&bytes[witness.start..witness.end], [0xab, 0xcd]);
}

#[test]
fn capped_layout_does_not_truncate_transaction_data() {
    let mut bytes = sample();
    let witness = bytes.len() - 9;
    let count = 4100u16;
    let mut stack = vec![0xfd];
    stack.extend(count.to_le_bytes());
    stack.resize(stack.len() + usize::from(count), 0);
    bytes.splice(witness..witness + 4, stack);
    let (tx, layout) = parse_transaction_with_layout(&bytes).unwrap();
    assert_eq!(tx.inputs[0].witness.len(), usize::from(count));
    assert_eq!(layout.fields.len(), 4096);
    assert!(layout.truncated);
    assert_eq!(tx.lock_time, 17);
}

#[test]
fn malformed_witness_and_trailing_bytes_have_identical_parser_results_with_tracing() {
    let bytes = sample();
    for end in 0..bytes.len() {
        let prefix = &bytes[..end];
        assert_eq!(
            parse_transaction_with_layout(prefix).unwrap_err(),
            parse_transaction(prefix).unwrap_err()
        );
    }

    let mut invalid_flag = bytes.clone();
    invalid_flag[5] = 3;
    assert_eq!(
        parse_transaction_with_layout(&invalid_flag).unwrap_err(),
        ParseError::InvalidWitnessFlag(3)
    );
    let mut trailing = bytes;
    trailing.push(0);
    assert_eq!(
        parse_transaction_with_layout(&trailing).unwrap_err(),
        ParseError::TrailingBytes
    );
}

#[test]
fn preimages_hash_to_the_same_digest_as_the_public_calculators() {
    let (tx, layout) = parse_transaction_with_layout(&sample()).unwrap();
    let legacy = sighash::explain_legacy(&tx, 1, &[0x51], 1).unwrap();
    let segwit = sighash::explain_segwit_v0(&tx, 1, &[0x51], 75_000, 1).unwrap();
    for (details, includes_wire_counts) in [(&legacy, true), (&segwit, false)] {
        let preimage = details.preimage.as_ref().unwrap();
        assert_eq!(details.hash_function(), "double_sha256");
        for kind in [FieldKind::Version, FieldKind::LockTime] {
            assert!(has_field(details, &layout.fields, kind, None));
        }
        for kind in [FieldKind::InputCount, FieldKind::OutputCount] {
            assert_eq!(
                has_field(details, &layout.fields, kind, None),
                includes_wire_counts
            );
        }
        assert_eq!(
            details.digest.as_slice(),
            Sha256::digest(Sha256::digest(preimage)).as_slice()
        );
        assert!(has_field(
            details,
            &layout.fields,
            FieldKind::PreviousVout,
            Some(0)
        ));
        assert!(has_field(
            details,
            &layout.fields,
            FieldKind::OutputValue,
            Some(0)
        ));
        assert!(!has_field(
            details,
            &layout.fields,
            FieldKind::ScriptSig,
            Some(1)
        ));
    }
    assert_eq!(legacy.digest, sighash::legacy(&tx, 1, &[0x51], 1).unwrap());
    assert_eq!(
        segwit.digest,
        sighash::segwit_v0(&tx, 1, &[0x51], 75_000, 1).unwrap()
    );

    let spent = prevouts(&tx);
    let taproot = sighash::explain_taproot_key_path(&tx, 1, &spent, 0, None).unwrap();
    let preimage = taproot.preimage.as_ref().unwrap();
    let tag = Sha256::digest(b"TapSighash");
    assert_eq!(taproot.hash_function(), "tagged_sha256");
    assert_eq!(&preimage[..32], tag.as_slice());
    assert_eq!(&preimage[32..64], tag.as_slice());
    assert_eq!(&preimage[64..66], [0, 0]);
    assert_eq!(
        taproot.digest.as_slice(),
        Sha256::digest(preimage).as_slice()
    );
    assert_eq!(
        taproot.digest,
        sighash::taproot_key_path(&tx, 1, &spent, 0, None).unwrap()
    );
}

#[test]
fn modes_commit_to_the_expected_original_fields() {
    let (tx, layout) = parse_transaction_with_layout(&sample()).unwrap();
    let single = sighash::explain_segwit_v0(&tx, 1, &[0x51], 75_000, 0x83).unwrap();
    assert!(!has_field(
        &single,
        &layout.fields,
        FieldKind::PreviousTxid,
        Some(0)
    ));
    assert!(has_field(
        &single,
        &layout.fields,
        FieldKind::PreviousTxid,
        Some(1)
    ));
    assert!(!has_field(
        &single,
        &layout.fields,
        FieldKind::OutputValue,
        Some(0)
    ));
    assert!(has_field(
        &single,
        &layout.fields,
        FieldKind::OutputValue,
        Some(1)
    ));
    assert!(has_field(
        &single,
        &layout.fields,
        FieldKind::Sequence,
        Some(1)
    ));

    let spent = prevouts(&tx);
    let taproot =
        sighash::explain_taproot_key_path(&tx, 1, &spent, 2, Some(&[0x50, 0x01])).unwrap();
    let legacy = sighash::explain_legacy(&tx, 1, &[0x51], 2).unwrap();
    assert!(!has_field(
        &taproot,
        &layout.fields,
        FieldKind::OutputValue,
        Some(1)
    ));
    assert!(has_field(
        &taproot,
        &layout.fields,
        FieldKind::Sequence,
        Some(0)
    ));
    assert!(!has_field(
        &legacy,
        &layout.fields,
        FieldKind::Sequence,
        Some(0)
    ));

    let mut edited = tx.clone();
    edited.inputs[0].sequence ^= 1;
    assert_ne!(
        taproot.digest,
        sighash::taproot_key_path(&edited, 1, &spent, 2, Some(&[0x50, 0x01])).unwrap()
    );
    assert_eq!(
        legacy.digest,
        sighash::legacy(&edited, 1, &[0x51], 2).unwrap()
    );
}

#[test]
fn single_without_a_matching_output_distinguishes_the_three_algorithms() {
    let (mut tx, layout) = parse_transaction_with_layout(&sample()).unwrap();
    tx.outputs.truncate(1);
    let legacy = sighash::explain_legacy(&tx, 1, &[0x51], 3).unwrap();
    assert_eq!(legacy.hash_function(), "legacy_single_constant");
    assert_eq!(legacy.preimage, None);
    assert_eq!(legacy.digest[0], 1);
    assert!(legacy.digest[1..].iter().all(|byte| *byte == 0));
    assert!(layout.fields.iter().all(|field| !legacy.commits_to(field)));
    assert!(sighash::explain_segwit_v0(&tx, 1, &[0x51], 75_000, 3)
        .unwrap()
        .preimage
        .is_some());

    let spent = prevouts(&tx);
    assert_eq!(
        sighash::explain_taproot_key_path(&tx, 1, &spent, 3, None).unwrap_err(),
        "SINGLE requires a matching output"
    );
    assert_eq!(
        sighash::explain_taproot_key_path(&tx, 1, &spent, 0x80, None).unwrap_err(),
        "invalid Taproot hash type"
    );
    assert_eq!(
        sighash::explain_taproot_key_path(&tx, 1, &spent, 0, Some(&[0x51])).unwrap_err(),
        "invalid annex prefix"
    );
    assert_eq!(
        sighash::explain_taproot_key_path(&tx, 1, &spent[..1], 0, None).unwrap_err(),
        "expected one spent output per input"
    );
    assert_eq!(
        sighash::explain_taproot_key_path(&tx, usize::MAX, &spent, 0, None).unwrap_err(),
        "input index out of range"
    );
    let missing_input = tx.inputs.len();
    assert_eq!(
        sighash::taproot_key_path(&tx, missing_input, &spent, 0, None),
        Err("input index out of range")
    );
    assert_eq!(
        sighash::legacy(&tx, missing_input, &[0x51], 1),
        Err("input index out of range")
    );
}
