//! Map XSD instance paths back to the original source without changing the XML.
use roxmltree::{Document, Node, NodeId};
use std::collections::HashMap;
use xsd_schema::validation::InstancePath;

type Key<'a> = (NodeId, Option<&'a str>, &'a str);

/// Created only on validation failure. Sibling positions count expanded names,
/// not prefixes. Deferred ID/IDREF errors refer to the original attribute.
pub(super) struct Locations<'a> {
    root: Node<'a, 'a>,
    children: HashMap<Key<'a>, Vec<Node<'a, 'a>>>,
}

impl<'a> Locations<'a> {
    pub(super) fn new(xml: &'a Document<'a>) -> Self {
        let mut children: HashMap<Key<'a>, Vec<_>> = HashMap::new();
        for element in xml.descendants().filter(Node::is_element) {
            let tag = element.tag_name();
            if let Some(parent) = element.parent() {
                children
                    .entry((parent.id(), tag.namespace(), tag.name()))
                    .or_default()
                    .push(element);
            }
        }
        Self {
            root: xml.root(),
            children,
        }
    }

    pub(super) fn offset(&self, path: &InstancePath) -> Option<usize> {
        let mut node = self.root;
        let mut offset = None;
        for step in path.steps() {
            let name = step.name();
            if let Some(n) = step.position() {
                let key = (node.id(), name.namespace(), name.local_name());
                node = *self.children.get(&key)?.get(n.checked_sub(1)?)?;
                offset = Some(node.range().start);
            } else if let Some(attr) = node
                .attributes()
                .find(|a| a.name() == name.local_name() && a.namespace() == name.namespace())
            {
                offset = Some(attr.range().start);
            }
        }
        offset
    }
}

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
    pub fn new(bytes: &[u8]) -> Self {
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

    pub fn position(&self, bytes: &[u8], offset: usize) -> (usize, usize) {
        let index = offset / BLOCK;
        let start = index * BLOCK;
        advance(
            self.0[index],
            &bytes[start..offset],
            start > 0 && bytes[start - 1] == b'\r',
        )
    }
}
