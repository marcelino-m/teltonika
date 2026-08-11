use crate::codec::error::DecodeError;

/// Bounds-checked big-endian cursor over a borrowed byte slice.
pub struct ByteCursor<'a> {
    buf: &'a [u8],
    pos: usize,
}

pub trait Decode: Sized {
    fn decode(r: &mut ByteCursor) -> Result<Self, DecodeError>;
}

impl<'a> ByteCursor<'a> {
    pub fn new(buf: &'a [u8]) -> Self {
        ByteCursor { buf, pos: 0 }
    }

    pub fn remaining(&self) -> usize {
        self.buf.len() - self.pos
    }

    pub fn position(&self) -> usize {
        self.pos
    }

    pub fn unreaded(&self) -> &'a [u8] {
        &self.buf[self.pos..]
    }

    pub fn take(&mut self, n: usize) -> Result<&'a [u8], DecodeError> {
        if self.remaining() < n {
            return Err(DecodeError::UnexpectedEof {
                needed: n,
                available: self.remaining(),
                at: self.pos,
            });
        }
        let (chunk, _) = self.buf[self.pos..].split_at(n);
        self.pos += n;
        Ok(chunk)
    }

    pub fn decode<T: Decode>(&mut self) -> Result<T, DecodeError> {
        T::decode(self)
    }
}

impl Decode for u8 {
    fn decode(crs: &mut ByteCursor) -> Result<Self, DecodeError> {
        Ok(crs.take(1)?[0])
    }
}

impl Decode for u16 {
    fn decode(crs: &mut ByteCursor) -> Result<Self, DecodeError> {
        let b = crs.take(2)?;
        Ok(u16::from_be_bytes(b.try_into().unwrap()))
    }
}

impl Decode for u32 {
    fn decode(crs: &mut ByteCursor) -> Result<Self, DecodeError> {
        let b = crs.take(4)?;
        Ok(u32::from_be_bytes(b.try_into().unwrap()))
    }
}

impl Decode for u64 {
    fn decode(crs: &mut ByteCursor) -> Result<Self, DecodeError> {
        let b = crs.take(8)?;
        Ok(u64::from_be_bytes(b.try_into().unwrap()))
    }
}

impl Decode for i16 {
    fn decode(crs: &mut ByteCursor) -> Result<Self, DecodeError> {
        let b = crs.take(2)?;
        Ok(i16::from_be_bytes(b.try_into().unwrap()))
    }
}

impl Decode for i32 {
    fn decode(crs: &mut ByteCursor) -> Result<Self, DecodeError> {
        let b = crs.take(4)?;
        Ok(i32::from_be_bytes(b.try_into().unwrap()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_primitives_in_order() {
        let data = [0x00, 0x01, 0x00, 0x00, 0x00, 0x02, 0xFF, 0xFE];
        let mut r = ByteCursor::new(&data);
        assert_eq!(r.decode::<u16>().unwrap(), 0x0001);
        assert_eq!(r.decode::<u32>().unwrap(), 0x0000_0002);
        assert_eq!(r.decode::<i16>().unwrap(), -2);
        assert_eq!(r.remaining(), 0);
    }

    #[test]
    fn u8_eof() {
        let data: [u8; 0] = [];
        let mut r = ByteCursor::new(&data);
        assert_eq!(
            r.decode::<u8>(),
            Err(DecodeError::UnexpectedEof {
                needed: 1,
                available: 0,
                at: 0
            })
        );
    }

    #[test]
    fn u16_eof_partial() {
        let data = [0x01];
        let mut r = ByteCursor::new(&data);
        assert_eq!(
            r.decode::<u16>(),
            Err(DecodeError::UnexpectedEof {
                needed: 2,
                available: 1,
                at: 0
            })
        );
    }

    #[test]
    fn u32_eof() {
        let data = [0x01, 0x02, 0x03];
        let mut r = ByteCursor::new(&data);
        assert_eq!(
            r.decode::<u32>(),
            Err(DecodeError::UnexpectedEof {
                needed: 4,
                available: 3,
                at: 0
            })
        );
    }

    #[test]
    fn u64_eof() {
        let data = [0u8; 7];
        let mut r = ByteCursor::new(&data);
        assert_eq!(
            r.decode::<u64>(),
            Err(DecodeError::UnexpectedEof {
                needed: 8,
                available: 7,
                at: 0
            })
        );
    }

    #[test]
    fn take_out_of_range() {
        let data = [1, 2, 3];
        let mut r = ByteCursor::new(&data);
        assert_eq!(
            r.take(10),
            Err(DecodeError::UnexpectedEof {
                needed: 10,
                available: 3,
                at: 0
            })
        );
    }

    #[test]
    fn take_advances_position() {
        let data = [1, 2, 3, 4];
        let mut r = ByteCursor::new(&data);
        assert_eq!(r.take(2).unwrap(), &[1, 2]);
        assert_eq!(r.position(), 2);
        assert_eq!(r.unreaded(), &[3, 4]);
        assert_eq!(r.take(2).unwrap(), &[3, 4]);
        assert_eq!(r.remaining(), 0);
    }

    #[test]
    fn unreaded_before_any_read_is_full_buffer() {
        let data = [1, 2, 3, 4];
        let r = ByteCursor::new(&data);
        assert_eq!(r.unreaded(), &data);
    }

    #[test]
    fn unreaded_reflects_position_after_take() {
        let data = [1, 2, 3, 4];
        let mut r = ByteCursor::new(&data);
        r.take(2).unwrap();
        assert_eq!(r.unreaded(), &[3, 4]);
    }

    #[test]
    fn unreaded_is_empty_once_fully_consumed() {
        let data = [1, 2, 3, 4];
        let mut r = ByteCursor::new(&data);
        r.take(4).unwrap();
        assert_eq!(r.unreaded(), &[] as &[u8]);
    }

    #[test]
    fn signed_extension() {
        let data = [0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF];
        let mut r = ByteCursor::new(&data);
        assert_eq!(r.decode::<i16>().unwrap(), -1);
        assert_eq!(r.decode::<i32>().unwrap(), -1);
    }
}
