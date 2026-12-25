//! Where an object lies in the file.

use circuit_model::{ObjectId, ScopeId};

/// The key of a record: 16 bytes, numbers with their highest byte first, so that keys sort as their fields do.
///
/// The records of a sheet lie together, and so do those of a circuit that has no sheet for them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Key {
    /// Always 0: the place for branches of a circuit in one file.
    pub branch: u16,
    /// The sheet or circuit the object lies in; [`ScopeId::FILE`] for circuits and sheets themselves.
    pub scope: ScopeId,
    /// What kind of object: [`circuit_model::Class`].
    pub class: u16,
    pub id: ObjectId,
}

/// Bytes of a key.
const LEN: usize = 16;

impl Key {
    pub fn new(scope: ScopeId, class: u16, id: ObjectId) -> Key {
        Key {
            branch: 0,
            scope,
            class,
            id,
        }
    }

    /// The bytes in the file.
    pub fn to_bytes(self) -> [u8; LEN] {
        let [b0, b1] = self.branch.to_be_bytes();
        let [s0, s1, s2, s3] = self.scope.0.to_be_bytes();
        let [c0, c1] = self.class.to_be_bytes();
        let [i0, i1, i2, i3, i4, i5, i6, i7] = self.id.0.to_be_bytes();
        [
            b0, b1, s0, s1, s2, s3, c0, c1, i0, i1, i2, i3, i4, i5, i6, i7,
        ]
    }

    /// The key of `bytes`; `None` for one of another length.
    pub fn from_bytes(bytes: &[u8]) -> Option<Key> {
        let [b0, b1, s0, s1, s2, s3, c0, c1, id @ ..] = <[u8; LEN]>::try_from(bytes).ok()?;
        Some(Key {
            branch: u16::from_be_bytes([b0, b1]),
            scope: ScopeId(u32::from_be_bytes([s0, s1, s2, s3])),
            class: u16::from_be_bytes([c0, c1]),
            id: ObjectId(u64::from_be_bytes(id)),
        })
    }
}
