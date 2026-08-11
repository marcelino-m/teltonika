pub mod codec8e;
pub mod crc;
pub mod cursor;
pub mod error;

use crate::avl::{AvlPacket, AvlRecord};
use cursor::ByteCursor;
use error::DecodeError;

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
    let mut r = ByteCursor::new(buf);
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
pub fn read_packet_data(
    h: Header,
    buf: &[u8],
) -> Result<(&[u8], &[u8]), DecodeError> {
    let mut r = ByteCursor::new(buf);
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

/// An AVL codec: its wire codec id and how to decode a single record.
trait AvlCodec {
    const CODEC: u8;

    fn parse_record<'a>(
        crs: &mut ByteCursor<'a>,
    ) -> Result<AvlRecord<'a>, DecodeError>;
}

/// Parses one Codec 8 Extended AVL packet, validating framing, record
/// counts, and CRC. Returns an error on any structural mismatch; an
/// unrecognized I/O id inside a record never causes a parse failure.
///
/// Expected input:
/// ```text
/// +----------+----------+-------+------+----------+------+------+
/// | Preamble | Data Len | Codec | Num1 | AVL Data | Num2 | CRC  |.....
/// |    4B    |    4B    |  1B   |  1B  | variable |  1B  |  4B  |.....
/// +----------+----------+-------+------+----------+------+------+
/// ```
fn parse_packet<C: AvlCodec>(
    buf: &[u8],
) -> Result<(AvlPacket<'_>, &[u8]), DecodeError> {
    let (header, rbuf) = read_header(buf)?;
    let (dbuf, rbuf) = read_packet_data(header, rbuf)?;
    let avl = read_avl_data::<C>(dbuf)?;
    Ok((avl, rbuf))
}

/// Parses the AVL data field (codec id, records, and record count check)
/// into an [`AvlPacket`].
fn read_avl_data<C: AvlCodec>(buf: &[u8]) -> Result<AvlPacket<'_>, DecodeError> {
    let mut crs = ByteCursor::new(buf);
    let codec_id = crs.decode::<u8>()?;
    if codec_id != C::CODEC {
        return Err(DecodeError::UnsupportedCodec(codec_id));
    }

    let num_r1 = crs.decode::<u8>()?;
    let mut records = Vec::with_capacity(num_r1 as usize);
    for _ in 0..num_r1 {
        records.push(C::parse_record(&mut crs)?);
    }

    let num_r2 = crs.decode::<u8>()?;
    if num_r2 != num_r1 {
        return Err(DecodeError::RecordCountMismatch {
            first: num_r1,
            second: num_r2,
        });
    }

    Ok(AvlPacket {
        codec: codec_id,
        records,
    })
}
