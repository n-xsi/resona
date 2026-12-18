//! Just enough protobuf to talk to Spotify's own services: read fields by number, write fields
//! by number. Messages that end early or make no sense simply read as having fewer fields.

/// One message's bytes.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Msg<'a>(pub(crate) &'a [u8]);

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Val<'a> {
    Int(u64),
    Bytes(&'a [u8]),
    /// A fixed-width number; nothing Resona reads uses them.
    Fixed,
}

fn varint(b: &mut &[u8]) -> Option<u64> {
    let mut out = 0u64;
    for i in 0..10 {
        let (&x, rest) = b.split_first()?;
        *b = rest;
        out |= ((x & 0x7f) as u64) << (7 * i);
        if x & 0x80 == 0 {
            return Some(out);
        }
    }
    None
}

fn take<'a>(b: &mut &'a [u8], n: usize) -> Option<&'a [u8]> {
    let (head, rest) = b.split_at_checked(n)?;
    *b = rest;
    Some(head)
}

pub(crate) struct Fields<'a>(&'a [u8]);

impl<'a> Iterator for Fields<'a> {
    type Item = (u32, Val<'a>);
    fn next(&mut self) -> Option<Self::Item> {
        if self.0.is_empty() {
            return None;
        }
        let read = |b: &mut &'a [u8]| {
            let tag = varint(b)?;
            let val = match tag & 7 {
                0 => Val::Int(varint(b)?),
                1 => take(b, 8).map(|_| Val::Fixed)?,
                2 => {
                    let n = usize::try_from(varint(b)?).ok()?;
                    Val::Bytes(take(b, n)?)
                }
                5 => take(b, 4).map(|_| Val::Fixed)?,
                _ => return None,
            };
            Some((u32::try_from(tag >> 3).ok()?, val))
        };
        let got = read(&mut self.0);
        if got.is_none() {
            self.0 = &[];
        }
        got
    }
}

impl<'a> Msg<'a> {
    pub(crate) fn fields(self) -> Fields<'a> {
        Fields(self.0)
    }

    pub(crate) fn all_bytes(self, n: u32) -> impl Iterator<Item = &'a [u8]> {
        self.fields().filter_map(move |(k, v)| match v {
            Val::Bytes(b) if k == n => Some(b),
            _ => None,
        })
    }

    pub(crate) fn bytes(self, n: u32) -> Option<&'a [u8]> {
        self.all_bytes(n).last()
    }

    pub(crate) fn msgs(self, n: u32) -> impl Iterator<Item = Msg<'a>> {
        self.all_bytes(n).map(Msg)
    }

    pub(crate) fn msg(self, n: u32) -> Option<Msg<'a>> {
        self.bytes(n).map(Msg)
    }

    /// Text, empty when missing or not text.
    pub(crate) fn text(self, n: u32) -> String {
        self.bytes(n).and_then(|b| std::str::from_utf8(b).ok()).unwrap_or("").to_owned()
    }

    pub(crate) fn int(self, n: u32) -> u64 {
        self.fields()
            .filter_map(|(k, v)| match v {
                Val::Int(i) if k == n => Some(i),
                _ => None,
            })
            .last()
            .unwrap_or(0)
    }

    /// A zigzag-encoded number (`sint32`).
    pub(crate) fn sint(self, n: u32) -> i64 {
        let v = self.int(n);
        (v >> 1) as i64 ^ -((v & 1) as i64)
    }
}

#[derive(Default)]
pub(crate) struct Out(pub(crate) Vec<u8>);

impl Out {
    fn varint(&mut self, mut v: u64) {
        while v >= 0x80 {
            self.0.push(v as u8 | 0x80);
            v >>= 7;
        }
        self.0.push(v as u8);
    }

    pub(crate) fn int(mut self, n: u32, v: u64) -> Self {
        self.varint((n as u64) << 3);
        self.varint(v);
        self
    }

    pub(crate) fn bytes(mut self, n: u32, b: &[u8]) -> Self {
        self.varint((n as u64) << 3 | 2);
        self.varint(b.len() as u64);
        self.0.extend_from_slice(b);
        self
    }

    pub(crate) fn text(self, n: u32, s: &str) -> Self {
        self.bytes(n, s.as_bytes())
    }

    pub(crate) fn msg(self, n: u32, m: Out) -> Self {
        self.bytes(n, &m.0)
    }

    /// Several small numbers in one field (a packed repeated enum).
    pub(crate) fn packed(self, n: u32, vals: &[u32]) -> Self {
        let mut inner = Out::default();
        for v in vals {
            inner.varint(*v as u64);
        }
        self.msg(n, inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let m = Out::default()
            .int(1, 300)
            .text(2, "hello")
            .msg(3, Out::default().int(1, 7))
            .msg(3, Out::default().int(1, 8))
            .packed(4, &[1, 3, 200]);
        let r = Msg(&m.0);
        assert_eq!(r.int(1), 300);
        assert_eq!(r.text(2), "hello");
        assert_eq!(r.msgs(3).map(|m| m.int(1)).collect::<Vec<_>>(), [7, 8]);
        assert_eq!(r.bytes(4), Some(&[1u8, 3, 200, 1][..]));
        assert_eq!(r.int(9), 0);
        assert_eq!(r.text(9), "");
    }

    #[test]
    fn zigzag() {
        assert_eq!(Msg(&Out::default().int(5, 24).0).sint(5), 12);
        assert_eq!(Msg(&Out::default().int(5, 3).0).sint(5), -2);
    }

    #[test]
    fn broken_input_just_ends() {
        // A length that runs past the end, an unfinished number, an unknown wire type.
        for b in [&[0x0a, 0x7f, 1][..], &[0x08, 0x80], &[0x0b], &[0xff; 12]] {
            assert_eq!(Msg(b).fields().count(), 0);
        }
        // What came before the damage is still read.
        assert_eq!(Msg(&[0x08, 5, 0x12, 0x50]).int(1), 5);
    }
}
