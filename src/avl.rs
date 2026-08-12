use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Priority {
    Low,
    High,
    Panic,
}

impl fmt::Display for Priority {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            Priority::Low => "Low",
            Priority::High => "High",
            Priority::Panic => "Panic",
        };
        write!(f, "{s}")
    }
}

/// The I/O elements of one AVL record, in wire order. Values are the raw
/// bytes as they appear on the wire; their width is `bytes.len()`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct IoElements<'a> {
    entries: Vec<(u16, &'a [u8])>,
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

#[derive(Debug, Clone, PartialEq)]
pub struct AvlRecord<'a> {
    pub event_id: u16,
    pub timestamp: i64, // Milliseconds since Unix epoch
    pub priority: Priority,
    pub location: Location,
    pub io_elements: IoElements<'a>,
}

impl<'a> fmt::Display for AvlRecord<'a> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "#{}  {}  [{}]  lat={}, long={}  spd={}km/h  sats={}  ios[{}]",
            self.event_id,
            self.timestamp,
            self.priority,
            self.location.lat,
            self.location.long,
            self.location.speed,
            self.location.nsats,
            self.io_elements.len()
        )
    }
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

/// A decoded Codec 8 Extended AVL packet: the codec id and its records.
#[derive(Debug, Clone, PartialEq)]
pub struct AvlPacket<'a> {
    pub codec: u8,
    pub records: Vec<AvlRecord<'a>>,
}

impl<'a> fmt::Display for AvlPacket<'a> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "codec={}  records={}", self.codec, self.records.len())?;
        for record in &self.records {
            writeln!(f, "  {record}")?;
        }
        Ok(())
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
