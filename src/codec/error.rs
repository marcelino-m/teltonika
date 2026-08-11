use std::fmt;

impl std::error::Error for DecodeError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DecodeError {
    UnexpectedEof {
        needed: usize,
        available: usize,
        at: usize,
    },
    BadPreamble(u32),
    UnsupportedCodec(u8),
    RecordCountMismatch {
        first: u8,
        second: u8,
    },
    DataFieldLenMismatch {
        declared: usize,
        actual: usize,
    },
    CrcMismatch {
        expected: u16,
        actual: u16,
    },
    TrailingBytes(usize),
    BadPriority(u8),
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DecodeError::UnexpectedEof {
                needed,
                available,
                at,
            } => write!(
                f,
                "unexpected end of buffer at offset {at}: needed {needed} bytes, {available} available"
            ),
            DecodeError::BadPreamble(v) => {
                write!(f, "bad preamble: expected 0, got {v:#010x}")
            }
            DecodeError::UnsupportedCodec(id) => {
                write!(f, "unsupported codec id: {id:#04x}")
            }
            DecodeError::RecordCountMismatch { first, second } => write!(
                f,
                "record count mismatch: header says {first}, trailer says {second}"
            ),
            DecodeError::DataFieldLenMismatch { declared, actual } => write!(
                f,
                "data field length mismatch: declared {declared}, actual {actual}"
            ),
            DecodeError::CrcMismatch { expected, actual } => {
                write!(
                    f,
                    "CRC mismatch: expected {expected:#06x}, got {actual:#06x}"
                )
            }
            DecodeError::TrailingBytes(n) => {
                write!(f, "{n} trailing byte(s) after packet")
            }
            DecodeError::BadPriority(v) => {
                write!(f, "bad priority value: {v}")
            }
        }
    }
}
