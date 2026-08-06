/// CRC-16/IBM (ARC) as used by Teltonika Codec framing.
/// https://wiki.teltonika-gps.com/view/Codec#CRC-16
pub fn crc16(data: &[u8]) -> u16 {
    let mut crc = 0;
    for &byte in data {
        crc ^= byte as u16;
        for _ in 0..8 {
            let carry = crc & 1;
            crc >>= 1;
            if carry == 1 {
                crc ^= 0xA001;
            }
        }
    }
    crc
}

#[cfg(test)]
mod tests {
    use super::*;
    fn hex_to_bytes(hex: &str) -> Vec<u8> {
        (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
            .collect()
    }

    #[test]
    fn crc16_matches_teltonika_avl_packet() {
        let data = hex_to_bytes(
            "08010000016B40D8EA30010000000000000000000000000000000105021503010101425E0F01F10000601A014E000000000000000001",
        );
        assert_eq!(crc16(&data), 0xC7CF);
    }

    #[test]
    fn crc16_matches_teltonika_avl_packet_2() {
        let data = hex_to_bytes(
            "08010000016B40D9AD80010000000000000000000000000000000103021503010101425E10000001",
        );
        assert_eq!(crc16(&data), 0xF22A);
    }
}
