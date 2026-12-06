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

struct Reader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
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

    fn variable_bytes(&mut self) -> Result<Vec<u8>, ParseError> {
        let len = self.count()?;
        Ok(self.take(len)?.to_vec())
    }
}

/// Decodes a transaction without validating consensus rules. IDs use wire byte order.
pub fn parse_transaction(bytes: &[u8]) -> Result<Transaction, ParseError> {
    let mut r = Reader { bytes, pos: 0 };
    let tx = read_transaction(&mut r)?;
    if r.pos != bytes.len() {
        return Err(ParseError::TrailingBytes);
    }
    Ok(tx)
}

fn read_transaction(r: &mut Reader<'_>) -> Result<Transaction, ParseError> {
    let version = r.u32()? as i32;
    let mut input_count = r.count()?;
    let mut has_witness = false;
    if input_count == 0 {
        let flag = r.byte()?;
        if flag != 1 {
            return Err(ParseError::InvalidWitnessFlag(flag));
        }
        has_witness = true;
        input_count = r.count()?;
    }
    let mut inputs = Vec::new();
    for _ in 0..input_count {
        inputs.push(TxIn {
            previous_txid: r.take(32)?.try_into().unwrap(),
            previous_output_index: r.u32()?,
            script_sig: r.variable_bytes()?,
            sequence: r.u32()?,
            witness: Vec::new(),
        });
    }
    let output_count = r.count()?;
    let mut outputs = Vec::new();
    for _ in 0..output_count {
        outputs.push(TxOut {
            value: r.u64()?,
            script_pubkey: r.variable_bytes()?,
        });
    }
    if has_witness {
        let mut any_witness = false;
        for input in &mut inputs {
            let item_count = r.count()?;
            any_witness |= item_count != 0;
            for _ in 0..item_count {
                input.witness.push(r.variable_bytes()?);
            }
        }
        if !any_witness {
            return Err(ParseError::SuperfluousWitness);
        }
    }
    let lock_time = r.u32()?;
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
    let mut reader = Reader { bytes, pos: 0 };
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
