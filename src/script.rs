use crate::{sighash, Transaction, TxOut};
use k256::ecdsa::signature::hazmat::PrehashVerifier;
use k256::{ecdsa, schnorr};
use ripemd::Ripemd160;
use sha2::{Digest, Sha256};

fn take_push(script: &[u8]) -> Option<(&[u8], &[u8])> {
    let (&length, rest) = script.split_first()?;
    if !(1..=75).contains(&length) {
        return None;
    }
    rest.split_at_checked(usize::from(length))
}

/// Supply previous outputs in transaction input order.
pub fn verify_input(
    tx: &Transaction,
    index: usize,
    prevouts: &[TxOut],
) -> Result<(), &'static str> {
    let input = tx.inputs.get(index).ok_or("input index out of range")?;
    if prevouts.len() != tx.inputs.len() {
        return Err("expected one spent output per input");
    }
    let prevout = &prevouts[index];
    let script = prevout.script_pubkey.as_slice();
    if let [0x51, 32, key @ ..] = script {
        if key.len() != 32 {
            return Err("unsupported output script");
        }
        if !input.script_sig.is_empty() {
            return Err("unexpected scriptSig");
        }
        let (signature, annex) = match input.witness.as_slice() {
            [signature] => (signature, None),
            [signature, annex] if annex.first() == Some(&0x50) => {
                (signature, Some(annex.as_slice()))
            }
            _ => return Err("expected a Taproot key-path witness"),
        };
        let (bytes, hash_type) = match signature.len() {
            64 => (signature.as_slice(), 0),
            65 if signature[64] != 0 => (&signature[..64], signature[64]),
            _ => return Err("invalid Taproot signature encoding"),
        };
        let digest = sighash::taproot_key_path(tx, index, prevouts, hash_type, annex)?;
        let signature =
            schnorr::Signature::try_from(bytes).map_err(|_| "invalid Schnorr signature")?;
        let key = k256::FieldBytes::try_from(key).map_err(|_| "invalid Taproot key")?;
        return schnorr::VerifyingKey::from_bytes(&key)
            .map_err(|_| "invalid Taproot key")?
            .verify_prehash(&digest, &signature)
            .map_err(|_| "signature verification failed");
    }

    let (key_hash, signature, key, segwit) = match script {
        [0x76, 0xa9, 20, key_hash @ .., 0x88, 0xac] if key_hash.len() == 20 => {
            if !input.witness.is_empty() {
                return Err("unexpected witness");
            }
            let (signature, rest) =
                take_push(&input.script_sig).ok_or("expected a signature push")?;
            let (key, rest) = take_push(rest).ok_or("expected a public key push")?;
            if !rest.is_empty() {
                return Err("unexpected data after public key");
            }
            (key_hash, signature, key, false)
        }
        [0, 20, key_hash @ ..] if key_hash.len() == 20 => {
            if !input.script_sig.is_empty() {
                return Err("unexpected scriptSig");
            }
            let [signature, key] = input.witness.as_slice() else {
                return Err("expected signature and public key in witness");
            };
            if key.len() != 33 {
                return Err("expected a compressed public key");
            }
            (key_hash, signature.as_slice(), key.as_slice(), true)
        }
        _ => return Err("unsupported output script"),
    };
    if Ripemd160::digest(Sha256::digest(key)).as_slice() != key_hash {
        return Err("public key does not match the spent output");
    }
    let (&hash_type, der) = signature.split_last().ok_or("missing signature")?;
    if !matches!(hash_type, 1..=3 | 0x81..=0x83) {
        return Err("invalid ECDSA hash type");
    }
    let signature = ecdsa::Signature::from_der(der).map_err(|_| "invalid DER signature")?;
    let digest = if segwit {
        let mut script_code = vec![0x76, 0xa9, 20];
        script_code.extend(key_hash);
        script_code.extend([0x88, 0xac]);
        sighash::segwit_v0(tx, index, &script_code, prevout.value, u32::from(hash_type))?
    } else {
        sighash::legacy(tx, index, script, u32::from(hash_type))?
    };
    ecdsa::VerifyingKey::from_sec1_bytes(key)
        .map_err(|_| "invalid public key")?
        .verify_prehash(&digest, &signature)
        .map_err(|_| "signature verification failed")
}
