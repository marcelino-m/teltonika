pub mod codec8e;
pub mod crc;
pub mod error;
pub mod reader;

use error::DecodeError;
use reader::Reader;

/// The preamble and declared data length of a Codec 8 Extended packet.
pub struct Header {
    data_len: usize,
}

const CRC_LEN: usize = 4;

impl Header {
    /// Size in bytes of the preamble and data length fields.
    pub const LEN: usize = 8;

    pub fn new(data_len: usize) -> Header {
        Header { data_len }
    }

    /// Length in bytes of the data field plus its trailing CRC-16.
    pub fn body_len(&self) -> usize {
        self.data_len + CRC_LEN
    }

    /// Declared length in bytes of the data field, without the CRC.
    pub fn data_len(&self) -> usize {
        self.data_len
    }
}

/// Reads and validates the packet preamble (must be zero) and returns the
/// parsed [`Header`] along with the remaining buffer.
///
/// Expected input:
/// ```text
/// +----------+----------+
/// | Preamble | Data Len |.....
/// |    4B    |    4B    |.....
/// +----------+----------+
/// ```
pub fn read_header(buf: &[u8]) -> Result<(Header, &[u8]), DecodeError> {
    let mut r = Reader::new(buf);
    let preamble = r.decode::<u32>()?;
    if preamble != 0 {
        return Err(DecodeError::BadPreamble(preamble));
    }

    let length = r.decode::<u32>()? as usize;
    Ok((Header::new(length), r.unreaded()))
}

/// Parses the packet data, validates it against the CRC-16, then
/// returns the AVL data and the remaining buffer.
///
/// Expected input:
/// ```text
/// +-------+------+----------+------+------+
/// | Codec | Num1 | AVL Data | Num2 | CRC  |.....
/// |  1B   |  1B  | variable |  1B  |  4B  |.....
/// +-------+------+----------+------+------+
/// ```
pub fn read_packet_data(h: Header, buf: &[u8]) -> Result<(&[u8], &[u8]), DecodeError> {
    let mut r = Reader::new(buf);
    let data = r.take(h.data_len())?;
    let crc = crc::crc16(data);
    let expected_crc = r.decode::<u32>()? as u16;
    if crc != expected_crc {
        return Err(DecodeError::CrcMismatch {
            expected: expected_crc,
            actual: crc,
        });
    }

    Ok((data, r.unreaded()))
}
