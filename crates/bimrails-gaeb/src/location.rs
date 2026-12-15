// Bound the scan per diagnostic even for compact XML without newlines.
// UTF-8 continuation bytes do not start a new character column.
const BLOCK: usize = 512;

#[derive(Debug)]
pub(super) struct Coordinates(Vec<(usize, usize)>);

// XML 1.0 §2.11. CRLF counts once even across two coordinate blocks.
fn advance((mut line, mut column): (usize, usize), bytes: &[u8], mut cr: bool) -> (usize, usize) {
    for &byte in bytes {
        match byte {
            b'\n' if cr => {}
            b'\r' | b'\n' => {
                line += 1;
                column = 1;
            }
            0x80..=0xbf => {}
            _ => column += 1,
        }
        cr = byte == b'\r';
    }
    (line, column)
}

pub(super) fn prefix(bytes: &[u8]) -> (usize, usize) {
    advance((1, 1), bytes, false)
}

impl Coordinates {
    pub(crate) fn new(bytes: &[u8]) -> Self {
        let mut points = Vec::with_capacity(bytes.len() / BLOCK + 1);
        let mut pos = (1, 1);
        points.push(pos);
        let mut cr = false;
        for block in bytes.as_chunks::<BLOCK>().0 {
            pos = advance(pos, block, cr);
            cr = block[BLOCK - 1] == b'\r';
            points.push(pos);
        }
        Self(points)
    }

    pub(crate) fn position(&self, bytes: &[u8], offset: usize) -> (usize, usize) {
        let index = offset / BLOCK;
        let start = index * BLOCK;
        advance(
            self.0[index],
            &bytes[start..offset],
            start > 0 && bytes[start - 1] == b'\r',
        )
    }
}

/// Opaque location in one translated document.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct Span(pub(crate) usize);
