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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Priority {
    Low,
    High,
    Panic,
}

/// The I/O elements of one AVL record, in wire order. Values are the raw
/// bytes as they appear on the wire; their width is `bytes.len()`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct IoElements<'a> {
    entries: Vec<(u16, &'a [u8])>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AvlRecord<'a> {
    pub event_id: u16,
    pub timestamp: i64, // Milliseconds since Unix epoch
    pub priority: Priority,
    pub location: Location,
    pub io: IoElements<'a>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Location {
    pub long: i32,
    pub lat: i32,
    pub alt: i16,
    pub angle: u16,
    pub nsats: u8,
    pub speed: u16,
}

impl<'a> IoElements<'a> {
    pub fn new() -> Self {
        IoElements {
            entries: Vec::new(),
        }
    }

    pub fn push(&mut self, id: u16, bytes: &'a [u8]) {
        self.entries.push((id, bytes));
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn get(&self, id: u16) -> Option<&'a [u8]> {
        self.entries.iter().find(|(k, _)| *k == id).map(|(_, v)| *v)
    }

    pub fn iter(&self) -> impl Iterator<Item = (u16, &'a [u8])> + '_ {
        self.entries.iter().map(|(k, v)| (*k, *v))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_returns_pushed_value() {
        let mut set = IoElements::new();
        set.push(239, &[1]); // Ignition
        assert_eq!(set.get(239), Some(&[1][..]));
        assert_eq!(set.get(240), None); // Movement
    }

    #[test]
    fn iter_preserves_wire_order() {
        let mut set = IoElements::new();
        set.push(240, &[1]); // Movement
        set.push(239, &[0]); // Ignition
        let order: Vec<_> = set.iter().map(|(id, _)| id).collect();
        assert_eq!(order, vec![240, 239]);
    }
}
