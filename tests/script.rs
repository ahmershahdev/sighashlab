use ripemd::Ripemd160;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use sighashlab::{parse_transaction, script::verify_input, TxOut};

#[derive(Deserialize)]
struct Example {
    hex: String,
    verify: Vec<PreviousOutput>,
}

#[derive(Deserialize)]
struct PreviousOutput {
    value: String,
    script: String,
}

#[test]
fn verifies_bitcoin_core_regtest_spends_and_rejects_an_altered_lock_time() {
    let examples: Vec<Example> =
        serde_json::from_str(include_str!("fixtures/regtest-spends.json")).unwrap();
    assert_eq!(examples.len(), 3);
    for example in examples {
        let mut tx = parse_transaction(&hex::decode(example.hex).unwrap()).unwrap();
        let spent: Vec<_> = example
            .verify
            .into_iter()
            .map(|output| TxOut {
                value: output.value.parse().unwrap(),
                script_pubkey: hex::decode(output.script).unwrap(),
            })
            .collect();
        assert_eq!(verify_input(&tx, 0, &spent), Ok(()));
        assert_eq!(
            verify_input(&tx, 1, &spent),
            Err("input index out of range")
        );
        assert_eq!(
            verify_input(&tx, 0, &[]),
            Err("expected one spent output per input")
        );
        tx.lock_time ^= 1;
        assert_eq!(
            verify_input(&tx, 0, &spent),
            Err("signature verification failed")
        );
    }
}

#[test]
fn rejects_malformed_unlocking_data_for_each_script_type() {
    let examples: Vec<Example> =
        serde_json::from_str(include_str!("fixtures/regtest-spends.json")).unwrap();
    for example in examples {
        let tx = parse_transaction(&hex::decode(example.hex).unwrap()).unwrap();
        let mut spent: Vec<_> = example
            .verify
            .into_iter()
            .map(|output| TxOut {
                value: output.value.parse().unwrap(),
                script_pubkey: hex::decode(output.script).unwrap(),
            })
            .collect();
        let check = |edited: sighashlab::Transaction, expected| {
            assert_eq!(verify_input(&edited, 0, &spent), Err(expected));
        };
        match spent[0].script_pubkey[..2] {
            [0x76, 0xa9] => {
                let mut edited = tx.clone();
                edited.inputs[0].witness.push(vec![1]);
                check(edited, "unexpected witness");
                let mut edited = tx.clone();
                edited.inputs[0].script_sig[0] = 0;
                check(edited, "expected a signature push");
                let mut edited = tx.clone();
                let key_start = 1 + usize::from(edited.inputs[0].script_sig[0]);
                edited.inputs[0].script_sig.truncate(key_start);
                check(edited, "expected a public key push");
                let mut edited = tx.clone();
                edited.inputs[0].script_sig.push(0);
                check(edited, "unexpected data after public key");
                let mut edited = tx.clone();
                edited.inputs[0].script_sig[key_start - 1] = 0;
                check(edited, "invalid ECDSA hash type");
                let mut edited = tx.clone();
                edited.inputs[0].script_sig[1] = 0;
                check(edited, "invalid DER signature");
            }
            [0, 20] => {
                let mut edited = tx.clone();
                edited.inputs[0].script_sig.push(1);
                check(edited, "unexpected scriptSig");
                let mut edited = tx.clone();
                edited.inputs[0].witness.pop();
                check(edited, "expected signature and public key in witness");
                let mut edited = tx.clone();
                edited.inputs[0].witness[1].push(1);
                check(edited, "expected a compressed public key");
                let mut edited = tx.clone();
                edited.inputs[0].witness[0].clear();
                check(edited, "missing signature");
                let mut edited = tx.clone();
                edited.inputs[0].witness[1][1] ^= 1;
                check(edited, "public key does not match the spent output");

                let mut edited = tx.clone();
                let invalid_key = &mut edited.inputs[0].witness[1];
                invalid_key.fill(0xff);
                invalid_key[0] = 2;
                let key_hash = Ripemd160::digest(Sha256::digest(invalid_key));
                spent[0].script_pubkey[2..].copy_from_slice(&key_hash);
                assert_eq!(verify_input(&edited, 0, &spent), Err("invalid public key"));
                spent[0].script_pubkey = vec![0x51];
                assert_eq!(
                    verify_input(&tx, 0, &spent),
                    Err("unsupported output script")
                );
            }
            [0x51, 32] => {
                let mut edited = tx.clone();
                edited.inputs[0].script_sig.push(1);
                check(edited, "unexpected scriptSig");
                let mut edited = tx.clone();
                edited.inputs[0].witness.clear();
                check(edited, "expected a Taproot key-path witness");
                let mut edited = tx.clone();
                edited.inputs[0].witness[0].push(0);
                check(edited, "invalid Taproot signature encoding");
                let mut edited = tx.clone();
                edited.inputs[0].witness[0].push(1);
                check(edited, "signature verification failed");
                let mut edited = tx.clone();
                edited.inputs[0].witness.push(vec![0x50]);
                check(edited, "signature verification failed");
                let mut edited = tx.clone();
                edited.inputs[0].witness[0].fill(0xff);
                check(edited, "invalid Schnorr signature");
                spent[0].script_pubkey[2..].fill(0xff);
                assert_eq!(verify_input(&tx, 0, &spent), Err("invalid Taproot key"));
                spent[0].script_pubkey.pop();
                assert_eq!(
                    verify_input(&tx, 0, &spent),
                    Err("unsupported output script")
                );
            }
            _ => panic!("unexpected fixture type"),
        }
    }
}
