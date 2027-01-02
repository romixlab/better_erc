//! The elements of an XML document with their attributes, as a tree. IPC-2581 states everything in attributes, so the
//! text between the elements is not kept, and neither are namespace prefixes.
//!
//! The document is not trusted: it has a limit on its elements and on how deep they lie in each other, and one with a
//! document type is refused, so no entity is ever expanded.

use quick_xml::events::{BytesStart, Event};
use quick_xml::{Decoder, Reader, XmlVersion};
use std::collections::BTreeMap;
use std::fmt;

/// The most elements of a document. The largest sample of the consortium (235 MB) has 4 million.
const ELEMENTS_MAX: usize = 40_000_000;
/// The most attributes of a document
const ATTRIBUTES_MAX: usize = 200_000_000;
/// How deep elements lie in each other at most; the schema needs about 15
const DEPTH_MAX: usize = 64;
/// The most different names of elements and attributes; the schema has about 800
const NAMES_MAX: usize = 4_096;

/// Why a document is not read
#[derive(Debug)]
pub(super) enum XmlError {
    /// It is not well formed, at this byte
    Syntax { at: u64, source: quick_xml::Error },
    /// It declares a document type
    DocumentType,
    /// It ends inside an element, or has none
    Cut,
    /// Something stands after the end of its root element
    Trailing,
    /// It has more of this than is read
    TooMuch(&'static str),
}

impl fmt::Display for XmlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            XmlError::Syntax { at, source } => {
                write!(f, "not well-formed XML at byte {at}: {source}")
            }
            XmlError::DocumentType => write!(f, "XML with a document type is not read"),
            XmlError::Cut => write!(f, "the XML document is cut off"),
            XmlError::Trailing => write!(f, "the XML document has a second root element"),
            XmlError::TooMuch(what) => write!(f, "the XML document has too many {what}"),
        }
    }
}

impl std::error::Error for XmlError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            XmlError::Syntax { source, .. } => Some(source),
            _ => None,
        }
    }
}

/// An element: where its attributes are, and its first child and next sibling by index. The root is element 0 and no
/// child of any, so 0 stands for none.
struct Element {
    name: u16,
    attributes: [u32; 2],
    child: u32,
    next: u32,
}

struct Attribute {
    name: u16,
    /// Its value in [`Document::values`]
    value: [u32; 2],
}

/// A document that was read
pub(super) struct Document {
    names: Vec<String>,
    elements: Vec<Element>,
    attributes: Vec<Attribute>,
    values: String,
}

impl Document {
    pub fn parse(text: &str) -> Result<Document, XmlError> {
        let mut reader = Reader::from_str(text);
        let decoder = reader.decoder();
        let mut tree = Tree::new();
        loop {
            let event = match reader.read_event() {
                Ok(event) => event,
                Err(source) => {
                    let at = reader.error_position();
                    return Err(XmlError::Syntax { at, source });
                }
            };
            let at = reader.buffer_position();
            match event {
                Event::Start(e) => tree.open(&e, decoder, at)?,
                Event::Empty(e) => {
                    tree.open(&e, decoder, at)?;
                    tree.open.pop();
                }
                Event::End(_) => {
                    tree.open.pop();
                }
                Event::DocType(_) => return Err(XmlError::DocumentType),
                Event::Eof => break,
                Event::Text(_)
                | Event::CData(_)
                | Event::Comment(_)
                | Event::Decl(_)
                | Event::PI(_)
                | Event::GeneralRef(_) => {}
            }
        }
        if !tree.open.is_empty() || tree.doc.elements.is_empty() {
            return Err(XmlError::Cut);
        }
        Ok(tree.doc)
    }

    /// The root element; a document that was read has one
    pub fn root(&self) -> Node<'_> {
        Node { doc: self, at: 0 }
    }
}

/// A document while it is read
struct Tree {
    doc: Document,
    /// The names by their bytes, as indices into [`Document::names`]
    ids: BTreeMap<Vec<u8>, u16>,
    /// The elements that are open, each with its last child
    open: Vec<[u32; 2]>,
}

impl Tree {
    fn new() -> Tree {
        Tree {
            doc: Document {
                names: Vec::new(),
                elements: Vec::new(),
                attributes: Vec::new(),
                values: String::new(),
            },
            ids: BTreeMap::new(),
            open: Vec::new(),
        }
    }

    fn name(&mut self, bytes: &[u8]) -> Result<u16, XmlError> {
        if let Some(id) = self.ids.get(bytes) {
            return Ok(*id);
        }
        let id = self.doc.names.len();
        if id >= NAMES_MAX {
            return Err(XmlError::TooMuch("different names"));
        }
        self.doc
            .names
            .push(String::from_utf8_lossy(bytes).into_owned());
        self.ids.insert(bytes.to_vec(), id as u16);
        Ok(id as u16)
    }

    fn open(&mut self, e: &BytesStart<'_>, decoder: Decoder, at: u64) -> Result<(), XmlError> {
        let id = self.doc.elements.len();
        if id > 0 && self.open.is_empty() {
            return Err(XmlError::Trailing);
        }
        if id >= ELEMENTS_MAX {
            return Err(XmlError::TooMuch("elements"));
        }
        if self.open.len() >= DEPTH_MAX {
            return Err(XmlError::TooMuch("elements inside each other"));
        }
        let name = self.name(e.local_name().as_ref())?;
        let first = self.doc.attributes.len() as u32;
        for attribute in e.attributes() {
            let attribute = attribute.map_err(|e| XmlError::Syntax {
                at,
                source: e.into(),
            })?;
            let value = attribute
                .decoded_and_normalized_value(XmlVersion::Implicit1_0, decoder)
                .map_err(|source| XmlError::Syntax { at, source })?;
            if self.doc.attributes.len() >= ATTRIBUTES_MAX {
                return Err(XmlError::TooMuch("attributes"));
            }
            let name = self.name(attribute.key.local_name().as_ref())?;
            let start = self.doc.values.len();
            self.doc.values.push_str(&value);
            let end = self.doc.values.len();
            let (Ok(start), Ok(end)) = (u32::try_from(start), u32::try_from(end)) else {
                return Err(XmlError::TooMuch("bytes of attributes"));
            };
            self.doc.attributes.push(Attribute {
                name,
                value: [start, end],
            });
        }
        let id = id as u32;
        self.doc.elements.push(Element {
            name,
            attributes: [first, self.doc.attributes.len() as u32],
            child: 0,
            next: 0,
        });
        if let Some([parent, last]) = self.open.last_mut() {
            match *last {
                0 => self.doc.elements[*parent as usize].child = id,
                last => self.doc.elements[last as usize].next = id,
            }
            *last = id;
        }
        self.open.push([id, 0]);
        Ok(())
    }
}

/// An element of a document
#[derive(Clone, Copy)]
pub(super) struct Node<'d> {
    doc: &'d Document,
    at: u32,
}

impl<'d> Node<'d> {
    fn element(self) -> &'d Element {
        &self.doc.elements[self.at as usize]
    }

    /// Its name without a namespace prefix
    pub fn name(self) -> &'d str {
        &self.doc.names[usize::from(self.element().name)]
    }

    /// An attribute, white space around it dropped; `None` for an empty one too
    pub fn attr(self, name: &str) -> Option<&'d str> {
        let [first, end] = self.element().attributes;
        let own = &self.doc.attributes[first as usize..end as usize];
        let found = own
            .iter()
            .find(|a| self.doc.names[usize::from(a.name)] == name)?;
        let [start, end] = found.value;
        let value = self.doc.values[start as usize..end as usize].trim();
        (!value.is_empty()).then_some(value)
    }

    pub fn children(self) -> impl Iterator<Item = Node<'d>> {
        let node = move |at: u32| (at != 0).then_some(Node { doc: self.doc, at });
        std::iter::successors(node(self.element().child), move |n| node(n.element().next))
    }

    /// The children of this name
    pub fn all(self, name: &str) -> impl Iterator<Item = Node<'d>> {
        self.children().filter(move |n| n.name() == name)
    }

    /// The first child of this name
    pub fn child(self, name: &str) -> Option<Node<'d>> {
        self.children().find(|n| n.name() == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tree_of_elements_and_attributes() {
        let text = r#"<?xml version="1.0"?><!-- x --><a:r one="1 &amp; 2"><b/>text<c d=" 3 " e=""/><b n="2"><c/></b></a:r>"#;
        let doc = Document::parse(text).unwrap();
        let root = doc.root();
        assert_eq!((root.name(), root.attr("one")), ("r", Some("1 & 2")));
        let names: Vec<&str> = root.children().map(Node::name).collect();
        assert_eq!(names, ["b", "c", "b"]);
        let c = root.child("c").unwrap();
        assert_eq!(
            (c.attr("d"), c.attr("e"), c.attr("f")),
            (Some("3"), None, None)
        );
        assert_eq!(root.all("b").filter_map(|b| b.attr("n")).count(), 1);
        assert_eq!(c.children().count(), 0);
    }

    fn refused(text: &str) -> String {
        Document::parse(text).err().unwrap().to_string()
    }

    #[test]
    fn what_is_refused() {
        assert!(refused("").contains("cut off"));
        assert!(refused("<a><b/>").contains("cut off"));
        assert!(refused("<a/><b/>").contains("second root"));
        assert!(refused("<a></b>").contains("not well-formed"));
        assert!(refused("<a b=\"&nothing;\"/>").contains("not well-formed"));
        assert!(refused("<!DOCTYPE a [<!ENTITY b \"c\">]><a/>").contains("document type"));
        let deep = "<a>".repeat(1_000_000);
        assert!(refused(&deep).contains("inside each other"));
        let names: String = (0..NAMES_MAX + 1).map(|i| format!("<a{i}/>")).collect();
        assert!(refused(&format!("<a>{names}</a>")).contains("different names"));
    }
}
