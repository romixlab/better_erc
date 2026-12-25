//! Ids that stay when an object is renamed or changed, and references to objects.

use std::fmt;

/// An object of a library. It never changes, not with a rename or a new value.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ObjectId(pub u64);

/// A circuit or a sheet: where objects lie. 0 is the library itself and never a circuit or a sheet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ScopeId(pub u32);

impl ScopeId {
    /// The library itself: its circuits and sheets lie here.
    pub const FILE: ScopeId = ScopeId(0);
}

impl fmt::Display for ObjectId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:016x}", self.0)
    }
}

impl fmt::Display for ScopeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:08x}", self.0)
    }
}

/// FNV-1a over length-prefixed parts, mixed once more: the ids of a format may not depend on a hash that can change.
fn hash(parts: &[&str]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut eat = |b: u8| {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    };
    for part in parts {
        (part.len() as u64)
            .to_le_bytes()
            .into_iter()
            .for_each(&mut eat);
        part.bytes().for_each(&mut eat);
    }
    h ^= h >> 33;
    h = h.wrapping_mul(0xff51_afd7_ed55_8ccd);
    h ^ (h >> 33)
}

impl ObjectId {
    /// The id an importer gives an object: the same parts always give the same id.
    pub fn derived(parts: &[&str]) -> ObjectId {
        ObjectId(hash(parts).max(1))
    }
}

impl ScopeId {
    /// The id an importer gives a circuit or a sheet.
    pub fn derived(parts: &[&str]) -> ScopeId {
        ScopeId(((hash(parts) >> 32) as u32).max(1))
    }
}

/// A reference to a node or a device of the same circuit.
///
/// A settled circuit refers by id. A name stands where a reader has not found the object: the text form, and a
/// circuit whose object is missing.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Ref {
    Id(ObjectId),
    Name(String),
}

impl Ref {
    pub fn id(&self) -> Option<ObjectId> {
        match self {
            Ref::Id(id) => Some(*id),
            Ref::Name(_) => None,
        }
    }
}

impl From<ObjectId> for Ref {
    fn from(id: ObjectId) -> Ref {
        Ref::Id(id)
    }
}

impl From<&str> for Ref {
    fn from(name: &str) -> Ref {
        Ref::Name(name.to_owned())
    }
}
