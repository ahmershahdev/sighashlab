use sighashlab::{parse_transaction, ParseError};

fn legacy() -> Vec<u8> {
    let mut tx = vec![1, 0, 0, 0, 1];
    tx.extend([0x11; 32]);
    tx.extend([2, 0, 0, 0, 1, 0x51, 0xff, 0xff, 0xff, 0xff, 1]);
    tx.extend(50_000u64.to_le_bytes());
    tx.extend([1, 0x51, 0, 0, 0, 0]);
    tx
}

fn segwit() -> Vec<u8> {
    let old = legacy();
    let mut tx = old[..4].to_vec();
    tx.extend([0, 1]);
    tx.extend(&old[4..old.len() - 4]);
    tx.extend([2, 1, 0xaa, 2, 0xbb, 0xcc]);
    tx.extend(&old[old.len() - 4..]);
    tx
}

#[test]
fn parses_legacy_fields() {
    let tx = parse_transaction(&legacy()).unwrap();
    assert_eq!(tx.version, 1);
    assert!(!tx.has_witness);
    assert_eq!(tx.inputs[0].previous_txid, [0x11; 32]);
    assert_eq!(tx.inputs[0].previous_output_index, 2);
    assert_eq!(tx.inputs[0].script_sig, [0x51]);
    assert_eq!(tx.inputs[0].sequence, u32::MAX);
    assert_eq!(tx.outputs[0].value, 50_000);
    assert_eq!(tx.outputs[0].script_pubkey, [0x51]);
    assert_eq!(tx.lock_time, 0);
}

#[test]
fn parses_witness_stack() {
    let tx = parse_transaction(&segwit()).unwrap();
    assert!(tx.has_witness);
    assert_eq!(tx.inputs[0].witness, vec![vec![0xaa], vec![0xbb, 0xcc]]);
}

#[test]
fn rejects_truncation_and_trailing_bytes() {
    let tx = segwit();
    for end in 0..tx.len() {
        assert!(
            parse_transaction(&tx[..end]).is_err(),
            "accepted {end} bytes"
        );
    }
    let mut extra = tx;
    extra.push(0);
    assert_eq!(parse_transaction(&extra), Err(ParseError::TrailingBytes));
}

#[test]
fn rejects_noncanonical_lengths_and_unknown_flags() {
    let mut tx = legacy();
    tx.splice(4..5, [0xfd, 1, 0]);
    assert_eq!(
        parse_transaction(&tx),
        Err(ParseError::NonCanonicalCompactSize)
    );
    let mut tx = segwit();
    tx[5] = 2;
    assert_eq!(
        parse_transaction(&tx),
        Err(ParseError::InvalidWitnessFlag(2))
    );
}

#[test]
fn rejects_empty_witness_encoding() {
    let mut tx = segwit();
    let witness_start = tx.len() - 10;
    tx.splice(witness_start..tx.len() - 4, [0]);
    assert_eq!(parse_transaction(&tx), Err(ParseError::SuperfluousWitness));
}

#[test]
fn parses_compact_size_script_lengths_and_rejects_oversized_counts() {
    for (index, size, length) in [
        (41, 253, vec![0xfd, 0xfd, 0]),
        (41, 65_536, vec![0xfe, 0, 0, 1, 0]),
    ] {
        let mut tx = legacy();
        let mut script = length;
        script.resize(script.len() + size, 0x51);
        tx.splice(index..index + 2, script);
        assert_eq!(
            parse_transaction(&tx).unwrap().inputs[0].script_sig.len(),
            size
        );
    }

    let before_inputs = [1, 0, 0, 0];
    let mut noncanonical = before_inputs.to_vec();
    noncanonical.extend([0xff, 1, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(
        parse_transaction(&noncanonical),
        Err(ParseError::NonCanonicalCompactSize)
    );
    let mut oversized = before_inputs.to_vec();
    oversized.extend([0xff, 0, 0, 0, 0, 1, 0, 0, 0]);
    assert_eq!(
        parse_transaction(&oversized),
        Err(ParseError::LengthOverflow)
    );
}

#[test]
fn decodes_mixed_block_transactions_and_rejects_extra_bytes() {
    let mut block = vec![0; 80];
    block[0] = 2;
    block[4] = 0x11;
    block[36] = 0x22;
    block[68..72].copy_from_slice(&1234u32.to_le_bytes());
    block[72..76].copy_from_slice(&0x207fffffu32.to_le_bytes());
    block[76..80].copy_from_slice(&42u32.to_le_bytes());
    block.push(2);
    block.extend(legacy());
    block.extend(segwit());

    let decoded = sighashlab::parse_block(&block).unwrap();
    assert_eq!(decoded.version, 2);
    assert_eq!(decoded.previous_block[0], 0x11);
    assert_eq!(decoded.merkle_root[0], 0x22);
    assert_eq!(decoded.time, 1234);
    assert_eq!(decoded.bits, 0x207fffff);
    assert_eq!(decoded.nonce, 42);
    assert_eq!(decoded.transactions.len(), 2);
    assert!(!decoded.transactions[0].has_witness);
    assert!(decoded.transactions[1].has_witness);
    assert!(sighashlab::parse_block(&block[..block.len() - 1]).is_err());
    block.push(0);
    assert_eq!(
        sighashlab::parse_block(&block),
        Err(ParseError::TrailingBytes)
    );
}

#[test]
fn parse_errors_have_user_facing_messages() {
    for error in [
        ParseError::UnexpectedEnd,
        ParseError::NonCanonicalCompactSize,
        ParseError::InvalidWitnessFlag(2),
        ParseError::SuperfluousWitness,
        ParseError::LengthOverflow,
        ParseError::TrailingBytes,
    ] {
        assert!(!error.to_string().is_empty());
    }
}
