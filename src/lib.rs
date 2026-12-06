use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transaction {
    pub version: i32,
    pub inputs: Vec<TxIn>,
    pub outputs: Vec<TxOut>,
    pub lock_time: u32,
    pub has_witness: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TxIn {
    pub previous_txid: [u8; 32],
    pub previous_output_index: u32,
    pub script_sig: Vec<u8>,
    pub sequence: u32,
    pub witness: Vec<Vec<u8>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TxOut {
    pub value: u64,
    pub script_pubkey: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    UnexpectedEnd,
    NonCanonicalCompactSize,
    InvalidWitnessFlag(u8),
    SuperfluousWitness,
    LengthOverflow,
    TrailingBytes,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}",
            match self {
                Self::UnexpectedEnd => "unexpected end of transaction",
                Self::NonCanonicalCompactSize => "non-canonical CompactSize integer",
                Self::InvalidWitnessFlag(_) => "unsupported witness flag",
                Self::SuperfluousWitness => "witness encoding contains no witness data",
                Self::LengthOverflow => "length exceeds the available input",
                Self::TrailingBytes => "trailing bytes after transaction",
            }
        )
    }
}

impl std::error::Error for ParseError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldKind {
    Version,
    WitnessMarker,
    WitnessFlag,
    InputCount,
    PreviousTxid,
    PreviousVout,
    ScriptSigLength,
    ScriptSig,
    Sequence,
    OutputCount,
    OutputValue,
    ScriptPubkeyLength,
    ScriptPubkey,
    WitnessCount,
    WitnessItemLength,
    WitnessItem,
    LockTime,
}

#[derive(Debug, PartialEq, Eq, serde::Serialize)]
pub struct WireField {
    pub kind: FieldKind,
    pub start: usize,
    pub end: usize,
    pub index: Option<usize>,
    pub item: Option<usize>,
}

#[derive(Debug, Default, PartialEq, Eq, serde::Serialize)]
pub struct WireLayout {
    pub fields: Vec<WireField>,
    pub truncated: bool,
}

struct Reader<'a> {
    bytes: &'a [u8],
    pos: usize,
    layout: Option<WireLayout>,
}

impl<'a> Reader<'a> {
    fn field<T>(
        &mut self,
        kind: FieldKind,
        index: Option<usize>,
        item: Option<usize>,
        read: impl FnOnce(&mut Self) -> Result<T, ParseError>,
    ) -> Result<T, ParseError> {
        let start = self.pos;
        let result = read(self)?;
        self.record(kind, index, item, start, self.pos);
        Ok(result)
    }

    fn record(
        &mut self,
        kind: FieldKind,
        index: Option<usize>,
        item: Option<usize>,
        start: usize,
        end: usize,
    ) {
        if let Some(layout) = &mut self.layout {
            if layout.fields.len() < 4096 {
                layout.fields.push(WireField {
                    kind,
                    start,
                    end,
                    index,
                    item,
                });
            } else {
                layout.truncated = true;
            }
        }
    }

    fn take(&mut self, len: usize) -> Result<&'a [u8], ParseError> {
        let end = self
            .pos
            .checked_add(len)
            .ok_or(ParseError::LengthOverflow)?;
        let bytes = self
            .bytes
            .get(self.pos..end)
            .ok_or(ParseError::UnexpectedEnd)?;
        self.pos = end;
        Ok(bytes)
    }

    fn byte(&mut self) -> Result<u8, ParseError> {
        Ok(self.take(1)?[0])
    }

    fn u32(&mut self) -> Result<u32, ParseError> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }

    fn u64(&mut self) -> Result<u64, ParseError> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }

    fn compact_size(&mut self) -> Result<u64, ParseError> {
        let prefix = self.byte()?;
        let value = match prefix {
            0xfd => u16::from_le_bytes(self.take(2)?.try_into().unwrap()) as u64,
            0xfe => self.u32()? as u64,
            0xff => self.u64()?,
            value => return Ok(value as u64),
        };
        let minimum = match prefix {
            0xfd => 0xfd,
            0xfe => 0x1_0000,
            _ => 0x1_0000_0000,
        };
        if value < minimum {
            return Err(ParseError::NonCanonicalCompactSize);
        }
        Ok(value)
    }

    fn count(&mut self) -> Result<usize, ParseError> {
        let count =
            usize::try_from(self.compact_size()?).map_err(|_| ParseError::LengthOverflow)?;
        if count > self.bytes.len() - self.pos {
            return Err(ParseError::LengthOverflow);
        }
        Ok(count)
    }

    fn variable_bytes(
        &mut self,
        length_kind: FieldKind,
        kind: FieldKind,
        index: Option<usize>,
        item: Option<usize>,
    ) -> Result<Vec<u8>, ParseError> {
        let len = self.field(length_kind, index, item, Self::count)?;
        self.field(kind, index, item, |r| Ok(r.take(len)?.to_vec()))
    }
}

/// Decodes a transaction without validating consensus rules. IDs use wire byte order.
pub fn parse_transaction(bytes: &[u8]) -> Result<Transaction, ParseError> {
    parse_transaction_inner(bytes, None).map(|(tx, _)| tx)
}

/// Returns half-open byte ranges in wire order. The layout stops recording after 4096 fields.
pub fn parse_transaction_with_layout(
    bytes: &[u8],
) -> Result<(Transaction, WireLayout), ParseError> {
    let (tx, layout) = parse_transaction_inner(bytes, Some(WireLayout::default()))?;
    Ok((tx, layout.unwrap()))
}

fn parse_transaction_inner(
    bytes: &[u8],
    layout: Option<WireLayout>,
) -> Result<(Transaction, Option<WireLayout>), ParseError> {
    let mut r = Reader {
        bytes,
        pos: 0,
        layout,
    };
    let tx = read_transaction(&mut r)?;
    if r.pos != bytes.len() {
        return Err(ParseError::TrailingBytes);
    }
    Ok((tx, r.layout))
}

fn read_transaction(r: &mut Reader<'_>) -> Result<Transaction, ParseError> {
    use FieldKind::*;

    let version = r.field(Version, None, None, Reader::u32)? as i32;
    let start = r.pos;
    let mut input_count = r.count()?;
    let has_witness = input_count == 0;
    if has_witness {
        r.record(WitnessMarker, None, None, start, r.pos);
        let flag = r.field(WitnessFlag, None, None, Reader::byte)?;
        if flag != 1 {
            return Err(ParseError::InvalidWitnessFlag(flag));
        }
        input_count = r.field(InputCount, None, None, Reader::count)?;
    } else {
        r.record(InputCount, None, None, start, r.pos);
    }

    let mut inputs = Vec::new();
    for index in 0..input_count {
        let index = Some(index);
        inputs.push(TxIn {
            previous_txid: r.field(PreviousTxid, index, None, |r| {
                Ok(r.take(32)?.try_into().unwrap())
            })?,
            previous_output_index: r.field(PreviousVout, index, None, Reader::u32)?,
            script_sig: r.variable_bytes(ScriptSigLength, ScriptSig, index, None)?,
            sequence: r.field(Sequence, index, None, Reader::u32)?,
            witness: Vec::new(),
        });
    }
    let output_count = r.field(OutputCount, None, None, Reader::count)?;
    let mut outputs = Vec::new();
    for index in 0..output_count {
        let index = Some(index);
        outputs.push(TxOut {
            value: r.field(OutputValue, index, None, Reader::u64)?,
            script_pubkey: r.variable_bytes(ScriptPubkeyLength, ScriptPubkey, index, None)?,
        });
    }
    if has_witness {
        let mut any_witness = false;
        for (index, input) in inputs.iter_mut().enumerate() {
            let index = Some(index);
            let item_count = r.field(WitnessCount, index, None, Reader::count)?;
            any_witness |= item_count != 0;
            for item in 0..item_count {
                input.witness.push(r.variable_bytes(
                    WitnessItemLength,
                    WitnessItem,
                    index,
                    Some(item),
                )?);
            }
        }
        if !any_witness {
            return Err(ParseError::SuperfluousWitness);
        }
    }
    let lock_time = r.field(LockTime, None, None, Reader::u32)?;
    Ok(Transaction {
        version,
        inputs,
        outputs,
        lock_time,
        has_witness,
    })
}

pub mod sighash;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub version: i32,
    pub previous_block: [u8; 32],
    pub merkle_root: [u8; 32],
    pub time: u32,
    pub bits: u32,
    pub nonce: u32,
    pub transactions: Vec<Transaction>,
}

/// Header hashes use wire byte order.
pub fn parse_block(bytes: &[u8]) -> Result<Block, ParseError> {
    let mut reader = Reader {
        bytes,
        pos: 0,
        layout: None,
    };
    let version = reader.u32()? as i32;
    let previous_block = reader.take(32)?.try_into().unwrap();
    let merkle_root = reader.take(32)?.try_into().unwrap();
    let time = reader.u32()?;
    let bits = reader.u32()?;
    let nonce = reader.u32()?;
    let count = reader.count()?;
    let mut transactions = Vec::new();
    for _ in 0..count {
        transactions.push(read_transaction(&mut reader)?);
    }
    if reader.pos != bytes.len() {
        return Err(ParseError::TrailingBytes);
    }
    Ok(Block {
        version,
        previous_block,
        merkle_root,
        time,
        bits,
        nonce,
        transactions,
    })
}

pub mod script;
pub mod template;
