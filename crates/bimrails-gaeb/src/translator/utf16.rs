//! Decodes UTF-16 input and maps UTF-8 offsets back to the original bytes.
//! Edits are encoded in the byte order of the input.

use std::sync::Arc;

#[derive(Clone, Copy, Debug)]
pub(super) enum Order {
    Big,
    Little,
}

impl Order {
    pub(super) fn matches(self, name: &str) -> bool {
        name.eq_ignore_ascii_case("UTF-16")
            || name.eq_ignore_ascii_case(match self {
                Self::Big => "UTF-16BE",
                Self::Little => "UTF-16LE",
            })
    }

    pub(super) fn append(self, value: &str, output: &mut Vec<u8>) {
        output.extend(value.encode_utf16().flat_map(match self {
            Self::Little => u16::to_le_bytes,
            Self::Big => u16::to_be_bytes,
        }));
    }
}

#[derive(Clone, Debug)]
pub(super) struct Utf16 {
    pub raw: Arc<[u8]>,
    pub order: Order,
    blocks: Arc<[(usize, usize)]>,
}

const BLOCK: usize = 256;

impl Utf16 {
    // XML 1.0 §4.3.3: the UTF-16 BOM identifies byte order and is not text.
    pub(super) fn decode(bytes: &[u8]) -> Option<(Self, String)> {
        let (order, body) = match bytes {
            [0xfe, 0xff, body @ ..] => (Order::Big, body),
            [0xff, 0xfe, body @ ..] => (Order::Little, body),
            _ => return None,
        };
        let (pairs, []) = body.as_chunks::<2>() else {
            return None;
        };
        let units = pairs.iter().map(|&pair| match order {
            Order::Big => u16::from_be_bytes(pair),
            Order::Little => u16::from_le_bytes(pair),
        });
        let text = char::decode_utf16(units)
            .collect::<Result<String, _>>()
            .ok()?;
        let source = Self {
            raw: bytes.into(),
            order,
            blocks: offsets(&text),
        };
        Some((source, text))
    }

    #[expect(
        clippy::arithmetic_side_effects,
        clippy::indexing_slicing,
        reason = "Each block starts at or before its requested UTF-8 offset and maps into the original UTF-16 buffer"
    )]
    pub(super) fn offset(&self, bytes: &[u8], offset: usize) -> usize {
        let (start, raw) = self.blocks[offset / BLOCK];
        raw + 2 * units(&bytes[start..offset])
    }
}

// One checkpoint per block bounds the scan for a decimal, edit or loss.
// A four-byte UTF-8 scalar contributes a second UTF-16 code unit.
fn units(bytes: &[u8]) -> usize {
    bytes
        .iter()
        .map(|&b| match b {
            0x80..=0xbf => 0,
            0xf0.. => 2,
            _ => 1,
        })
        .sum()
}

#[expect(
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    reason = "Monotone character boundaries partition decoded text and each code unit accounts for two input bytes"
)]
fn offsets(text: &str) -> Arc<[(usize, usize)]> {
    let (mut start, mut raw) = (0, 2);
    (0..=text.len())
        .step_by(BLOCK)
        .map(|pos| {
            let end = text.floor_char_boundary(pos);
            raw += 2 * units(&text.as_bytes()[start..end]);
            start = end;
            (start, raw)
        })
        .collect()
}
