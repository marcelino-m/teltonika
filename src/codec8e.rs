use crate::avl::{AvlRecord, Header, IoElements, Location, Priority};
use crate::crc::crc16;
use crate::error::DecodeError;
use crate::reader::Reader;

const CODEC_8_EXTENDED: u8 = 0x8E;

/// A decoded Codec 8 Extended AVL packet: the codec id and its records.
#[derive(Debug, Clone, PartialEq)]
pub struct AvlPacket<'a> {
    pub codec: u8,
    pub records: Vec<AvlRecord<'a>>,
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
pub fn parse_packet(buf: &[u8]) -> Result<(AvlPacket<'_>, &[u8]), DecodeError> {
    let (header, rbuf) = read_header(buf)?;
    let (dbuf, rbuf) = read_packet_data(header, rbuf)?;
    let avl = read_avl_data(dbuf)?;
    Ok((avl, rbuf))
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
    let crc = crc16(data);
    let expected_crc = r.decode::<u32>()? as u16;
    if crc != expected_crc {
        return Err(DecodeError::CrcMismatch {
            expected: expected_crc,
            actual: crc,
        });
    }

    Ok((data, r.unreaded()))
}

/// Parses the AVL data field (codec id, records, and record count check)
/// into an [`AvlPacket`].
pub fn read_avl_data(buf: &[u8]) -> Result<AvlPacket<'_>, DecodeError> {
    let mut reader = Reader::new(buf);
    let codec_id = reader.decode::<u8>()?;
    if codec_id != CODEC_8_EXTENDED {
        return Err(DecodeError::UnsupportedCodec(codec_id));
    }

    let num_r1 = reader.decode::<u8>()?;
    let mut records = Vec::with_capacity(num_r1 as usize);
    for _ in 0..num_r1 {
        records.push(parse_avl_record(&mut reader)?);
    }

    let num_r2 = reader.decode::<u8>()?;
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

fn from_val(v: u8) -> Result<Priority, DecodeError> {
    match v {
        0 => Ok(Priority::Low),
        1 => Ok(Priority::High),
        2 => Ok(Priority::Panic),
        other => Err(DecodeError::BadPriority(other)),
    }
}

fn parse_avl_record<'a>(reader: &mut Reader<'a>) -> Result<AvlRecord<'a>, DecodeError> {
    let timestamp = reader.decode::<u64>()? as i64;
    let priority = from_val(reader.decode::<u8>()?)?;
    let location = parse_location(reader)?;
    let (event_id, io) = parse_io_elements(reader)?;

    Ok(AvlRecord {
        event_id,
        timestamp,
        priority,
        location,
        io,
    })
}

fn parse_location(reader: &mut Reader) -> Result<Location, DecodeError> {
    Ok(Location {
        long: reader.decode::<i32>()?,
        lat: reader.decode::<i32>()?,
        alt: reader.decode::<i16>()?,
        angle: reader.decode::<u16>()?,
        nsats: reader.decode::<u8>()?,
        speed: reader.decode::<u16>()?,
    })
}

/// Reads the Codec 8 Extended I/O block: a 2-byte event id followed by the
/// N1/N2/N4/N8/NX buckets, each `[count][ (id, value)... ]` with a 2-byte id
/// and, for NX, an extra 2-byte length per entry.
fn parse_io_elements<'a>(reader: &mut Reader<'a>) -> Result<(u16, IoElements<'a>), DecodeError> {
    let event_id = reader.decode::<u16>()?;
    let _total_ids = reader.decode::<u16>()?;
    let mut set = IoElements::new();

    read_bucket(reader, &mut set, 1)?;
    read_bucket(reader, &mut set, 2)?;
    read_bucket(reader, &mut set, 4)?;
    read_bucket(reader, &mut set, 8)?;
    read_variable_bucket(reader, &mut set)?;

    Ok((event_id, set))
}

fn read_bucket<'a>(
    reader: &mut Reader<'a>,
    set: &mut IoElements<'a>,
    width: usize,
) -> Result<(), DecodeError> {
    let count = reader.decode::<u16>()?;
    for _ in 0..count {
        let id = reader.decode::<u16>()?;
        let bytes = reader.take(width)?;
        set.push(id, bytes);
    }
    Ok(())
}

fn read_variable_bucket<'a>(
    reader: &mut Reader<'a>,
    set: &mut IoElements<'a>,
) -> Result<(), DecodeError> {
    let count = reader.decode::<u16>()?;
    for _ in 0..count {
        let id = reader.decode::<u16>()?;
        let len = reader.decode::<u16>()? as usize;
        let bytes = reader.take(len)?;
        set.push(id, bytes);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::avl::Priority;

    fn hex_to_bytes(hex: &str) -> Vec<u8> {
        (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
            .collect()
    }

    /// One hand-built Codec 8 Extended record: timestamp=1, priority=High,
    /// GPS all zero, event_id=0, and one I/O in each bucket (N1/N2/N4/N8),
    /// no NX entries. Mirrors codec8e::record::tests::parses_record_with_one_io_per_bucket.
    fn sample_record_hex() -> &'static str {
        concat!(
            "0000000000000001", // timestamp
            "01",               // priority = High
            "00000000",         // longitude
            "00000000",         // latitude
            "0000",             // altitude
            "0000",             // angle
            "05",               // satellites
            "0000",             // speed
            "0000",             // event_id
            "0004",             // total_ids
            "0001",
            "00EF",
            "01", // n1: id=239 Ignition, val=1
            "0001",
            "0042",
            "3039", // n2: id=66 ExternalVoltage, val=12345
            "0001",
            "0010",
            "000003E8", // n4: id=16 TotalOdometer, val=1000
            "0001",
            "000B",
            "0102030405060708", // n8: id=11 Iccid1
            "0000",             // nx count
        )
    }

    /// Wraps `codec8e` data-field bytes (codec id .. num records 2) into a
    /// full packet with preamble, declared length, and a correct CRC.
    fn wrap_packet(data_field: &[u8]) -> Vec<u8> {
        let mut full = vec![0u8, 0, 0, 0]; // preamble
        full.extend_from_slice(&(data_field.len() as u32).to_be_bytes());
        full.extend_from_slice(data_field);
        let crc = crc16(data_field);
        full.extend_from_slice(&(crc as u32).to_be_bytes());
        full
    }

    fn sample_data_field() -> Vec<u8> {
        let mut data_field = vec![0x8E, 0x01]; // codec id, num records 1
        data_field.extend_from_slice(&hex_to_bytes(sample_record_hex()));
        data_field.push(0x01); // num records 2
        data_field
    }

    #[test]
    fn rejects_bad_preamble() {
        let data = [0x00, 0x00, 0x00, 0x01];
        assert_eq!(parse_packet(&data), Err(DecodeError::BadPreamble(1)));
    }

    #[test]
    fn rejects_truncated_packet() {
        let data = [0x00, 0x00, 0x00];
        assert_eq!(
            parse_packet(&data),
            Err(DecodeError::UnexpectedEof {
                needed: 4,
                available: 3,
                at: 0,
            })
        );
    }

    #[test]
    fn rejects_unsupported_codec() {
        let data_field = [0x08u8]; // classic Codec8 id, unsupported here
        let full = wrap_packet(&data_field);
        assert_eq!(
            parse_packet(&full),
            Err(DecodeError::UnsupportedCodec(0x08))
        );
    }

    #[test]
    fn end_to_end_synthetic_codec8e_packet() {
        let full = wrap_packet(&sample_data_field());

        let (packet, _) = parse_packet(&full).expect("valid sample packet decodes");
        assert_eq!(packet.codec, 0x8E);
        assert_eq!(packet.records.len(), 1);

        let record = &packet.records[0];
        assert_eq!(record.timestamp, 1);
        assert_eq!(record.priority, Priority::High);
        assert_eq!(record.location.nsats, 5);
        assert_eq!(record.io.len(), 4);
        assert_eq!(record.io.get(239), Some(&[0x01][..])); // Ignition
        assert_eq!(record.io.get(66), Some(&[0x30, 0x39][..])); // ExternalVoltage
        assert_eq!(record.io.get(16), Some(&[0x00, 0x00, 0x03, 0xE8][..])); // TotalOdometer
    }

    #[test]
    fn parses_real_device_sample_packet() {
        // Captured device packet, per the Teltonika Codec 8 Extended sample
        // decoding table (wiki.teltonika-gps.com/view/Codec#Codec_8_Extended).
        let hex = concat!(
            "00000000",         // preamble
            "0000004A",         // data field length
            "8E",               // codec id
            "01",               // number of records (header)
            "0000016B412CEE00", // timestamp: 2019-06-10 11:36:32 GMT
            "01",               // priority = High
            "00000000",         // longitude
            "00000000",         // latitude
            "0000",             // altitude
            "0000",             // angle
            "00",               // satellites
            "0000",             // speed
            "0001",             // event io id
            "0005",             // total ids
            "0001",
            "0001",
            "01", // n1: id=1 DIN1, val=1
            "0001",
            "0011",
            "001D", // n2: id=17 AxisX, val=29
            "0001",
            "0010",
            "015E2C88", // n4: id=16 TotalOdometer, val=22960776
            "0002",
            "000B",
            "000000003544C87A", // n8: id=11 Iccid1
            "000E",
            "000000001DD7E06A", // n8: id=14 Iccid2
            "0000",             // nx count
            "01",               // number of records (trailer)
            "00002994",         // crc-16
        );
        let data = hex_to_bytes(hex);

        let (packet, _) = parse_packet(&data).expect("real device sample decodes");
        assert_eq!(packet.codec, 0x8E);
        assert_eq!(packet.records.len(), 1);

        let record = &packet.records[0];
        assert_eq!(record.timestamp, 1_560_166_592_000);
        assert_eq!(record.priority, Priority::High);
        assert_eq!(record.location.nsats, 0);
        assert_eq!(record.event_id, 1);
        assert_eq!(record.io.len(), 5);
        assert_eq!(record.io.get(1), Some(&[0x01][..])); // DIN1
        assert_eq!(record.io.get(17), Some(&[0x00, 0x1D][..])); // AxisX
        assert_eq!(record.io.get(16), Some(&[0x01, 0x5E, 0x2C, 0x88][..])); // TotalOdometer
        assert_eq!(
            record.io.get(11), // Iccid1
            Some(&[0x00, 0x00, 0x00, 0x00, 0x35, 0x44, 0xC8, 0x7A][..])
        );
        assert_eq!(
            record.io.get(14), // Iccid2
            Some(&[0x00, 0x00, 0x00, 0x00, 0x1D, 0xD7, 0xE0, 0x6A][..])
        );
    }

    #[test]
    fn rejects_bad_crc() {
        let data_field = sample_data_field();
        let mut full = vec![0u8, 0, 0, 0];
        full.extend_from_slice(&(data_field.len() as u32).to_be_bytes());
        full.extend_from_slice(&data_field);
        full.extend_from_slice(&0xDEAD_BEEFu32.to_be_bytes());

        let err = parse_packet(&full);
        assert!(matches!(err, Err(DecodeError::CrcMismatch { .. })));
    }

    #[test]
    fn rejects_record_count_mismatch() {
        let mut data_field = sample_data_field();
        let last = data_field.len() - 1;
        data_field[last] = 0x02; // num records 2 says 2, header said 1
        let full = wrap_packet(&data_field);

        assert_eq!(
            parse_packet(&full),
            Err(DecodeError::RecordCountMismatch {
                first: 1,
                second: 2
            })
        );
    }

    #[test]
    fn unknown_io_id_does_not_fail_parsing() {
        // Rewrite the N1 entry's id from 239 (Ignition) to an unused id (0xFFFE).
        let mut data_field = sample_data_field();
        let id_pos = data_field
            .windows(2)
            .position(|w| w == [0x00, 0xEF])
            .expect("n1 io id present");
        data_field[id_pos] = 0xFF;
        data_field[id_pos + 1] = 0xFE;
        let full = wrap_packet(&data_field);

        let (packet, _) = parse_packet(&full).expect("unknown io id must not abort parsing");
        assert_eq!(packet.records[0].io.get(0xFFFE), Some(&[0x01][..]));
    }

    #[test]
    fn parses_record_with_one_io_per_bucket() {
        // timestamp=1, priority=1(High), gps all zero,
        // event_id=0, total_ids=4,
        // n1: 1x (id=239 Ignition, val=1)
        // n2: 1x (id=66 ExternalVoltage, val=12345 -> 12.345V)
        // n4: 1x (id=16 TotalOdometer, val=1000)
        // n8: 1x (id=11 Iccid1, val=0x0102030405060708)
        // nx: 0
        let hex = concat!(
            "0000000000000001", // timestamp
            "01",               // priority
            "00000000",         // longitude
            "00000000",         // latitude
            "0000",             // altitude
            "0000",             // angle
            "00",               // satellites
            "0000",             // speed
            "0000",             // event_id
            "0004",             // total_ids
            "0001",
            "00EF",
            "01", // n1: count, id=239, val
            "0001",
            "0042",
            "3039", // n2: count, id=66, val=12345
            "0001",
            "0010",
            "000003E8", // n4: count, id=16, val=1000
            "0001",
            "000B",
            "0102030405060708", // n8: count, id=11, val
            "0000",             // nx count
        );
        let data = hex_to_bytes(hex);
        let mut reader = Reader::new(&data);
        let record = parse_avl_record(&mut reader).unwrap();

        assert_eq!(record.timestamp, 1);
        assert_eq!(record.priority, Priority::High);
        assert_eq!(record.event_id, 0);
        assert_eq!(record.io.len(), 4);
        assert_eq!(record.io.get(239), Some(&[0x01][..])); // Ignition
        assert_eq!(record.io.get(66), Some(&[0x30, 0x39][..])); // ExternalVoltage
        assert_eq!(record.io.get(16), Some(&[0x00, 0x00, 0x03, 0xE8][..])); // TotalOdometer
        assert_eq!(
            record.io.get(11), // Iccid1
            Some(&[0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08][..])
        );
        assert_eq!(reader.remaining(), 0);
    }

    #[test]
    fn bad_priority_is_rejected() {
        let hex = concat!(
            "0000000000000001",
            "05", // invalid priority
            "00000000",
            "00000000",
            "0000",
            "0000",
            "00",
            "0000",
            "0000",
            "0000",
            "0000",
            "0000",
            "0000",
            "0000",
            "0000",
        );
        let data = hex_to_bytes(hex);
        let mut reader = Reader::new(&data);
        assert_eq!(
            parse_avl_record(&mut reader),
            Err(DecodeError::BadPriority(5))
        );
    }
    #[test]
    fn parses_fixed_15_bytes() {
        let data = [
            0x00, 0x00, 0x00, 0x01, // longitude
            0x00, 0x00, 0x00, 0x02, // latitude
            0x00, 0x03, // altitude
            0x00, 0x04, // angle
            0x05, // satellites
            0x00, 0x06, // speed
        ];
        let mut reader = Reader::new(&data);
        let gps = parse_location(&mut reader).unwrap();
        assert_eq!(
            gps,
            Location {
                long: 1,
                lat: 2,
                alt: 3,
                angle: 4,
                nsats: 5,
                speed: 6,
            }
        );
        assert_eq!(reader.remaining(), 0);
    }
}
