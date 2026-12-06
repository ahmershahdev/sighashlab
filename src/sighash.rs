use crate::{FieldKind, Transaction, TxOut, WireField};
use sha2::{Digest, Sha256};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Algorithm {
    Legacy,
    SegwitV0,
    Taproot,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct HashMode {
    base: u32,
    anyone_can_pay: bool,
}

impl HashMode {
    fn from_type(hash_type: u32) -> Self {
        Self {
            base: hash_type & 0x1f,
            anyone_can_pay: hash_type & 0x80 != 0,
        }
    }

    fn all_outputs(self) -> bool {
        !matches!(self.base, 2 | 3)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct SignatureHash {
    pub digest: [u8; 32],
    pub preimage: Option<Vec<u8>>,
    algorithm: Algorithm,
    index: usize,
    mode: HashMode,
}

impl SignatureHash {
    pub fn hash_function(&self) -> &'static str {
        match (self.algorithm, self.preimage.is_some()) {
            (_, false) => "legacy_single_constant",
            (Algorithm::Taproot, true) => "tagged_sha256",
            _ => "double_sha256",
        }
    }

    /// Reports commitments to original wire fields, including fields covered through subhashes.
    pub fn commits_to(&self, field: &WireField) -> bool {
        use FieldKind::*;
        if self.preimage.is_none() {
            return false;
        }
        let current = field.index == Some(self.index);
        match field.kind {
            Version | LockTime => true,
            InputCount => self.algorithm == Algorithm::Legacy && !self.mode.anyone_can_pay,
            PreviousTxid | PreviousVout => current || !self.mode.anyone_can_pay,
            Sequence => {
                current
                    || (!self.mode.anyone_can_pay
                        && (self.algorithm == Algorithm::Taproot || self.mode.all_outputs()))
            }
            OutputCount => self.algorithm == Algorithm::Legacy && self.mode.all_outputs(),
            OutputValue | ScriptPubkeyLength | ScriptPubkey => {
                self.mode.all_outputs() || (self.mode.base == 3 && current)
            }
            WitnessMarker | WitnessFlag | ScriptSigLength | ScriptSig | WitnessCount
            | WitnessItemLength | WitnessItem => false,
        }
    }
}

fn hash(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(Sha256::digest(bytes)).into()
}

fn compact_size(value: usize, out: &mut Vec<u8>) {
    let value = value as u64;
    match value {
        0..=0xfc => out.push(value as u8),
        0xfd..=0xffff => {
            out.push(0xfd);
            out.extend((value as u16).to_le_bytes());
        }
        0x1_0000..=0xffff_ffff => {
            out.push(0xfe);
            out.extend((value as u32).to_le_bytes());
        }
        _ => {
            out.push(0xff);
            out.extend(value.to_le_bytes());
        }
    }
}

fn output_bytes(output: &TxOut, out: &mut Vec<u8>) {
    out.extend(output.value.to_le_bytes());
    compact_size(output.script_pubkey.len(), out);
    out.extend(&output.script_pubkey);
}

/// Supply the spent value and executed scriptCode without its CompactSize prefix.
pub fn segwit_v0(
    tx: &Transaction,
    input_index: usize,
    script_code: &[u8],
    value: u64,
    hash_type: u32,
) -> Result<[u8; 32], &'static str> {
    Ok(explain_segwit_v0(tx, input_index, script_code, value, hash_type)?.digest)
}

pub fn explain_segwit_v0(
    tx: &Transaction,
    input_index: usize,
    script_code: &[u8],
    value: u64,
    hash_type: u32,
) -> Result<SignatureHash, &'static str> {
    let input = tx
        .inputs
        .get(input_index)
        .ok_or("input index out of range")?;
    let mode = HashMode::from_type(hash_type);
    let base = mode.base;
    let anyone_can_pay = mode.anyone_can_pay;
    let mut prevouts = Vec::new();
    let mut sequences = Vec::new();
    let mut outputs = Vec::new();
    if !anyone_can_pay {
        for item in &tx.inputs {
            prevouts.extend(item.previous_txid);
            prevouts.extend(item.previous_output_index.to_le_bytes());
        }
    }
    if !anyone_can_pay && mode.all_outputs() {
        for item in &tx.inputs {
            sequences.extend(item.sequence.to_le_bytes());
        }
    }
    if mode.all_outputs() {
        for item in &tx.outputs {
            output_bytes(item, &mut outputs);
        }
    } else if base == 3 && input_index < tx.outputs.len() {
        output_bytes(&tx.outputs[input_index], &mut outputs);
    }
    let zero = [0u8; 32];
    let prevouts_hash = if anyone_can_pay {
        zero
    } else {
        hash(&prevouts)
    };
    let sequences_hash = if anyone_can_pay || base == 2 || base == 3 {
        zero
    } else {
        hash(&sequences)
    };
    let outputs_hash = if base == 2 || (base == 3 && input_index >= tx.outputs.len()) {
        zero
    } else {
        hash(&outputs)
    };
    let mut preimage = Vec::new();
    preimage.extend(tx.version.to_le_bytes());
    preimage.extend(prevouts_hash);
    preimage.extend(sequences_hash);
    preimage.extend(input.previous_txid);
    preimage.extend(input.previous_output_index.to_le_bytes());
    compact_size(script_code.len(), &mut preimage);
    preimage.extend(script_code);
    preimage.extend(value.to_le_bytes());
    preimage.extend(input.sequence.to_le_bytes());
    preimage.extend(outputs_hash);
    preimage.extend(tx.lock_time.to_le_bytes());
    preimage.extend(hash_type.to_le_bytes());
    Ok(SignatureHash {
        digest: hash(&preimage),
        preimage: Some(preimage),
        algorithm: Algorithm::SegwitV0,
        index: input_index,
        mode,
    })
}

fn outpoint(input: &crate::TxIn, bytes: &mut Vec<u8>) {
    bytes.extend(input.previous_txid);
    bytes.extend(input.previous_output_index.to_le_bytes());
}

fn script_bytes(script: &[u8], bytes: &mut Vec<u8>) {
    compact_size(script.len(), bytes);
    bytes.extend(script);
}

fn strip_code_separators(mut script: &[u8]) -> Vec<u8> {
    let mut result = Vec::new();
    while let Some((&opcode, rest)) = script.split_first() {
        let length_size = match opcode {
            76 => 1,
            77 => 2,
            78 => 4,
            _ => 0,
        };
        let Some(length_bytes) = rest.get(..length_size) else {
            break;
        };
        let length = if length_size == 0 {
            if opcode <= 75 {
                opcode as usize
            } else {
                0
            }
        } else {
            let mut padded = [0; 4];
            padded[..length_size].copy_from_slice(length_bytes);
            u32::from_le_bytes(padded) as usize
        };
        if length > rest.len() - length_size {
            break;
        }
        let end = 1 + length_size + length;
        if opcode != 0xab {
            result.extend(&script[..end]);
        }
        script = &script[end..];
    }
    result.extend(script);
    result
}

/// Supply scriptCode after interpreter preprocessing. The legacy SINGLE special case is preserved.
pub fn legacy(
    tx: &Transaction,
    index: usize,
    script_code: &[u8],
    hash_type: u32,
) -> Result<[u8; 32], &'static str> {
    Ok(explain_legacy(tx, index, script_code, hash_type)?.digest)
}

pub fn explain_legacy(
    tx: &Transaction,
    index: usize,
    script_code: &[u8],
    hash_type: u32,
) -> Result<SignatureHash, &'static str> {
    let input = tx.inputs.get(index).ok_or("input index out of range")?;
    let mode = HashMode::from_type(hash_type);
    let base = mode.base;
    if base == 3 && index >= tx.outputs.len() {
        let mut one = [0; 32];
        one[0] = 1;
        return Ok(SignatureHash {
            digest: one,
            preimage: None,
            algorithm: Algorithm::Legacy,
            index,
            mode,
        });
    }
    let script = strip_code_separators(script_code);
    let mut bytes = tx.version.to_le_bytes().to_vec();
    if mode.anyone_can_pay {
        bytes.push(1);
        outpoint(input, &mut bytes);
        script_bytes(&script, &mut bytes);
        bytes.extend(input.sequence.to_le_bytes());
    } else {
        compact_size(tx.inputs.len(), &mut bytes);
        for (i, input) in tx.inputs.iter().enumerate() {
            outpoint(input, &mut bytes);
            script_bytes(if i == index { &script } else { &[] }, &mut bytes);
            let sequence = if i != index && matches!(base, 2 | 3) {
                0
            } else {
                input.sequence
            };
            bytes.extend(sequence.to_le_bytes());
        }
    }
    match base {
        2 => bytes.push(0),
        3 => {
            compact_size(index + 1, &mut bytes);
            for _ in 0..index {
                bytes.extend([0xff; 8]);
                bytes.push(0);
            }
            output_bytes(&tx.outputs[index], &mut bytes);
        }
        _ => {
            compact_size(tx.outputs.len(), &mut bytes);
            for output in &tx.outputs {
                output_bytes(output, &mut bytes);
            }
        }
    }
    bytes.extend(tx.lock_time.to_le_bytes());
    bytes.extend(hash_type.to_le_bytes());
    Ok(SignatureHash {
        digest: hash(&bytes),
        preimage: Some(bytes),
        algorithm: Algorithm::Legacy,
        index,
        mode,
    })
}

/// Supply spent outputs in input order and include the annex prefix byte if present.
pub fn taproot_key_path(
    tx: &Transaction,
    index: usize,
    prevouts: &[TxOut],
    hash_type: u8,
    annex: Option<&[u8]>,
) -> Result<[u8; 32], &'static str> {
    Ok(explain_taproot_key_path(tx, index, prevouts, hash_type, annex)?.digest)
}

pub fn explain_taproot_key_path(
    tx: &Transaction,
    index: usize,
    prevouts: &[TxOut],
    hash_type: u8,
    annex: Option<&[u8]>,
) -> Result<SignatureHash, &'static str> {
    let wire_index = u32::try_from(index).map_err(|_| "input index out of range")?;
    let input = tx.inputs.get(index).ok_or("input index out of range")?;
    if prevouts.len() != tx.inputs.len() {
        return Err("expected one spent output per input");
    }
    if !matches!(hash_type, 0..=3 | 0x81..=0x83) {
        return Err("invalid Taproot hash type");
    }
    if annex.is_some_and(|bytes| bytes.first() != Some(&0x50)) {
        return Err("invalid annex prefix");
    }
    let mode = HashMode::from_type(u32::from(hash_type));
    let base = mode.base;
    let anyone_can_pay = mode.anyone_can_pay;
    let mut message = vec![0, hash_type];
    message.extend(tx.version.to_le_bytes());
    message.extend(tx.lock_time.to_le_bytes());
    if !anyone_can_pay {
        let mut points = Vec::new();
        let mut amounts = Vec::new();
        let mut scripts = Vec::new();
        let mut sequences = Vec::new();
        for (input, prevout) in tx.inputs.iter().zip(prevouts) {
            outpoint(input, &mut points);
            amounts.extend(prevout.value.to_le_bytes());
            script_bytes(&prevout.script_pubkey, &mut scripts);
            sequences.extend(input.sequence.to_le_bytes());
        }
        for data in [points, amounts, scripts, sequences] {
            message.extend(Sha256::digest(data));
        }
    }
    if mode.all_outputs() {
        let mut outputs = Vec::new();
        for output in &tx.outputs {
            output_bytes(output, &mut outputs);
        }
        message.extend(Sha256::digest(outputs));
    }
    message.push(u8::from(annex.is_some()));
    if anyone_can_pay {
        outpoint(input, &mut message);
        output_bytes(&prevouts[index], &mut message);
        message.extend(input.sequence.to_le_bytes());
    } else {
        message.extend(wire_index.to_le_bytes());
    }
    if let Some(annex) = annex {
        let mut bytes = Vec::new();
        script_bytes(annex, &mut bytes);
        message.extend(Sha256::digest(bytes));
    }
    if base == 3 {
        let mut bytes = Vec::new();
        output_bytes(
            tx.outputs
                .get(index)
                .ok_or("SINGLE requires a matching output")?,
            &mut bytes,
        );
        message.extend(Sha256::digest(bytes));
    }
    let tag = Sha256::digest(b"TapSighash");
    let mut preimage = Vec::with_capacity(64 + message.len());
    preimage.extend(tag);
    preimage.extend(tag);
    preimage.extend(message);
    Ok(SignatureHash {
        digest: Sha256::digest(&preimage).into(),
        preimage: Some(preimage),
        algorithm: Algorithm::Taproot,
        index,
        mode,
    })
}

#[cfg(test)]
mod tests {
    use super::{compact_size, strip_code_separators};

    #[test]
    fn compact_sizes_use_the_smallest_wire_encoding() {
        let cases = [
            (0xfc, &[0xfc][..]),
            (0xfd, &[0xfd, 0xfd, 0]),
            (0xffff, &[0xfd, 0xff, 0xff]),
            (0x1_0000, &[0xfe, 0, 0, 1, 0]),
            (0xffff_ffff, &[0xfe, 0xff, 0xff, 0xff, 0xff]),
        ];
        #[cfg(target_pointer_width = "64")]
        let cases = cases
            .into_iter()
            .chain([(0x1_0000_0000, &[0xff, 0, 0, 0, 0, 1, 0, 0, 0][..])]);
        for (value, expected) in cases {
            let mut encoded = Vec::new();
            compact_size(value, &mut encoded);
            assert_eq!(encoded, expected);
        }
    }

    #[test]
    fn code_separators_inside_pushes_and_malformed_tails_are_preserved() {
        for tail in [&[77, 1][..], &[76, 2, 0xab]] {
            let mut script = vec![
                0xab, 1, 0xab, 76, 1, 0xab, 77, 1, 0, 0xab, 78, 1, 0, 0, 0, 0xab, 0xab,
            ];
            script.extend(tail);
            let mut expected = vec![1, 0xab, 76, 1, 0xab, 77, 1, 0, 0xab, 78, 1, 0, 0, 0, 0xab];
            expected.extend(tail);
            assert_eq!(strip_code_separators(&script), expected);
        }
    }
}
