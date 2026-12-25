//! Writes, reads and changes a file.

use crate::convert::{self, Mismatch};
use crate::key::Key;
use crate::order::places;
use crate::records::{self as r, EntryOwned};
use crate::shown::{self, Description};
use crate::types::{self, Conflict, Fit};
use circuit_model::limits::OBJECTS_MAX;
use circuit_model::{
    Body, Circuit, Class, Library, ModelError, Object, ObjectId, ScopeId, Sheet, Unread,
};
use exact_units::Bytes;
use shrink_wrap::prelude::*;
use std::collections::{BTreeMap, HashMap};
use std::fmt;
use ww_tape::sink::TapeSink;
use ww_tape::*;
use ww_version::{FullVersion, Version};

/// The largest file that is opened.
pub const FILE_MAX: Bytes<u32> = Bytes::new(1 << 30);

/// The root of the track's key: which application's tracks these are.
const ROOT: u64 = 0x6369_7263_7569_7401;
/// The type of the track's values in [`crate::records`].
const ENTRY: &str = "Entry";

/// Why a file cannot be written, opened or changed.
#[derive(Debug)]
pub enum Error {
    /// The bytes are no tape, or the tape cannot be written.
    Tape(Box<dyn std::error::Error + Send + Sync>),
    /// The file is a tape without circuits.
    NoCircuits,
    /// More bytes than [`FILE_MAX`].
    TooLong,
    /// The file has no edit of this number.
    NoEdit(i64),
    /// The library, or what the file holds, breaks a rule of the model.
    Model(ModelError),
    /// An object that has no record.
    Object { name: String, cause: Mismatch },
    /// A change to something that a newer version wrote, or a copy of it into a new file.
    Newer { name: String },
    /// The record types of the file read the same bytes as something else.
    Types(Conflict),
    /// A change to a file whose record types and those of this version both have something that the other has not.
    Apart,
    /// The file is damaged, so an edit would make the loss final.
    Damaged(Vec<String>),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Tape(e) => write!(f, "{e}"),
            Error::NoCircuits => write!(f, "the file holds no circuits"),
            Error::TooLong => write!(f, "the file is longer than {FILE_MAX}"),
            Error::NoEdit(n) => write!(f, "the file has no edit {n}"),
            Error::Model(e) => write!(f, "{e}"),
            Error::Object { name, cause } => write!(f, "{name}: {cause}"),
            Error::Newer { name } => write!(
                f,
                "{name} was written by a newer version, and not all of it is known here: it can stay as it is or be \
                 removed, but not changed or copied"
            ),
            Error::Types(e) => write!(f, "the file is of another line of versions: {e}"),
            Error::Apart => write!(
                f,
                "the file was written by a version with other kinds or fields, and lacks some of this one: it can be \
                 read, but not changed"
            ),
            Error::Damaged(losses) => {
                write!(
                    f,
                    "the file is damaged and cannot be changed: {}",
                    losses.join("; ")
                )
            }
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Tape(e) => Some(&**e),
            Error::Model(e) => Some(e),
            Error::Types(e) => Some(e),
            _ => None,
        }
    }
}

impl From<ModelError> for Error {
    fn from(e: ModelError) -> Error {
        Error::Model(e)
    }
}

fn tape(e: impl std::error::Error + Send + Sync + 'static) -> Error {
    Error::Tape(Box::new(e))
}

/// The circuits of a file and what is to be said about them.
#[derive(Clone, Debug, PartialEq)]
pub struct Opened {
    pub library: Library,
    /// The number of the edit these are the circuits after, from 0.
    pub edit: i64,
    /// What could not be read of a damaged file. A reference to something lost is a name with its id.
    pub losses: Vec<String>,
    /// What a newer version wrote that is no object here.
    pub notes: Vec<String>,
}

/// A record of a file.
struct Held {
    bytes: Vec<u8>,
    /// Its place among its neighbours.
    order: Option<i64>,
    /// It is a circuit or a sheet with fields of a newer version, which a change would drop.
    guarded: bool,
}

/// A file as read, with what a change needs.
struct Contents {
    opened: Opened,
    held: BTreeMap<Key, Held>,
    definitions: Vec<Vec<u8>>,
    fit: Fit,
}

fn track_id() -> (TrackKey, ClockKey) {
    let names = [Segment::Name("circuit"), Segment::Name("objects")];
    (
        track_key(ROOT, &names),
        clock_key(ROOT, &[Segment::Name("edit")], 1),
    )
}

fn version() -> Version<'static> {
    let part = |i: usize| -> u32 {
        let of = env!("CARGO_PKG_VERSION")
            .split('.')
            .nth(i)
            .and_then(|p| p.parse().ok());
        of.unwrap_or_default()
    };
    Version::new(part(0), part(1), part(2))
}

/// Record types, as a file names and describes them.
struct Types<'a> {
    hash: [u8; 8],
    bundle: &'a [u8],
}

const OURS: Types<'static> = Types {
    hash: r::SOURCE_API_HASH,
    bundle: r::SOURCE_BUNDLE,
};

fn spec<'a>(clock: ClockNum, types: &'a Types<'_>) -> TrackSpec<'a> {
    TrackSpec {
        key: track_id().0,
        clock,
        dimensions: RefVec::Slice { slice: &[] },
        items: Items::ShrinkWrap(TypeRef {
            bundle: RefVec::new_bytes(&types.hash),
            krate: FullVersion::new(env!("CARGO_PKG_NAME"), version()),
            path: ENTRY,
            wire: r::SOURCE_WIRE,
        }),
        label: "circuit/objects",
        repeat: TrackRepeat::KEYED,
        kind: TrackKind::Events(EventsDef::INSTANTS),
        relations: RefVec::Slice { slice: &[] },
        owner: [0; 32],
        defined_twice: false,
    }
}

/// Holds the clock, the type description and the track in `definitions`.
fn define(definitions: &mut Definitions, types: &Types<'_>) -> Result<TrackNum, Error> {
    let bundle = Describe::Bundle {
        hash: RefVec::new_bytes(&types.hash),
        bytes: RefVec::new_bytes(types.bundle),
    };
    definitions.define_all(&[bundle]).map_err(tape)?;
    let clock = definitions
        .define_clock(ClockSpec::order(track_id().1, "edit"))
        .map_err(tape)?;
    definitions.define_track(spec(clock, types)).map_err(tape)
}

fn options() -> ChainOptions {
    ChainOptions {
        tapes: PieceTapes::One,
        writer: WriterOptions {
            sync: SyncPolicy::None,
            clock: ClockRef::NONE,
            ..WriterOptions::default()
        },
        ..ChainOptions::default()
    }
}

/// The owner of every file is the same: nothing in a file says who wrote it or when.
const OWNER: OwnerId = OwnerId(*b"circuit file, written by anybody");

/// Writes a library as a new file. The same library gives the same bytes.
///
/// # Errors
///
/// A library without a circuit, one that breaks a rule of the model, and one with objects of a newer version.
pub fn create(library: &Library) -> Result<Vec<u8>, Error> {
    if library.circuits.is_empty() {
        return Err(Error::NoCircuits);
    }
    library.check()?;
    let wanted = wanted(library, &BTreeMap::new())?;
    begin(&OURS, &wanted)
}

/// Writes the records of a new file, which `types` describes.
fn begin(types: &Types<'_>, records: &[Change]) -> Result<Vec<u8>, Error> {
    let mut definitions = Definitions::new();
    let track = define(&mut definitions, types)?;
    let store = MemPieces::<u64>::new();
    let chain = PieceChain::create_on(store.clone(), OWNER, 0, &[], options()).map_err(tape)?;
    finish(chain, &store, &definitions, track, 0, records)
}

type Change = (Key, Option<Vec<u8>>);

/// Writes one edit as one group, which a cut leaves whole or takes whole.
fn finish(
    mut chain: PieceChain<MemPieces<u64>>,
    store: &MemPieces<u64>,
    definitions: &Definitions,
    track: TrackNum,
    edit: i64,
    changes: &[Change],
) -> Result<Vec<u8>, Error> {
    let keys: Vec<[u8; 16]> = changes.iter().map(|(k, _)| k.to_bytes()).collect();
    let puts: Vec<GroupPut<'_>> = changes
        .iter()
        .zip(&keys)
        .map(|((_, value), key)| match value {
            Some(v) => GroupPut::key(track, edit, key, v),
            None => GroupPut::delete_key(track, edit, key),
        })
        .collect();
    chain.put_group(definitions, &puts).map_err(tape)?;
    chain.close().map_err(tape)?;
    let whole = store.get(&0).map_err(tape)?.ok_or(Error::NoCircuits)?;
    whole.to_vec().map_err(tape)
}

fn encode(entry: &EntryOwned, name: impl FnOnce() -> String) -> Result<Vec<u8>, Error> {
    entry.to_ww_bytes_owned().map_err(|_codec| Error::Object {
        name: name(),
        cause: Mismatch::Number,
    })
}

/// The records of a library, by key. `held` are those of the file it goes into: they keep their places, and what is
/// unread stays as it is.
fn wanted(library: &Library, held: &BTreeMap<Key, Held>) -> Result<Vec<Change>, Error> {
    let place = |k: &Key| held.get(k).and_then(|h| h.order);
    let mut out = Vec::new();
    let circuit_key = |c: &Circuit| {
        Key::new(
            ScopeId::FILE,
            Class::Circuit as u16,
            ObjectId(c.id.0.into()),
        )
    };
    let orders = places(
        &library
            .circuits
            .iter()
            .map(|c| place(&circuit_key(c)))
            .collect::<Vec<_>>(),
    );
    for (c, order) in library.circuits.iter().zip(orders) {
        let entry = EntryOwned::Circuit(r::CircuitOwned {
            name: c.name.clone(),
            order,
            title: c.title.clone(),
            doc: c.doc.clone(),
            remark: c.remark.clone(),
            aside: c.aside.clone(),
        });
        out.push((
            circuit_key(c),
            Some(encode(&entry, || format!("circuit {}", c.name))?),
        ));

        let sheet_key =
            |s: &Sheet| Key::new(ScopeId::FILE, Class::Sheet as u16, ObjectId(s.id.0.into()));
        let orders = places(
            &c.sheets
                .iter()
                .map(|s| place(&sheet_key(s)))
                .collect::<Vec<_>>(),
        );
        for (s, order) in c.sheets.iter().zip(orders) {
            let name = || format!("sheet {}", s.name);
            let record = convert::pack_sheet(s, c.id, order).map_err(|cause| Error::Object {
                name: name(),
                cause,
            })?;
            let entry = EntryOwned::Sheet(record);
            out.push((sheet_key(s), Some(encode(&entry, name)?)));
        }

        let key = |o: &Object| Key::new(o.sheet.unwrap_or(c.id), o.body.class(), o.id);
        let orders = places(&c.objects.iter().map(|o| place(&key(o))).collect::<Vec<_>>());
        for (o, order) in c.objects.iter().zip(orders) {
            let key = key(o);
            if let Some(unread) = &o.unread {
                if held.get(&key).is_none_or(|h| h.bytes != unread.record) {
                    return Err(Error::Newer {
                        name: c.describe(o.id),
                    });
                }
                out.push((key, Some(unread.record.clone())));
                continue;
            }
            let record = convert::pack(o, order).map_err(|cause| Error::Object {
                name: c.describe(o.id),
                cause,
            })?;
            out.push((
                key,
                Some(encode(&EntryOwned::Object(record), || c.describe(o.id))?),
            ));
        }
    }
    Ok(out)
}

/// Whether the bytes start as those of a tape file; what is on it, [`open`] tells.
pub fn is_tape(bytes: &[u8]) -> bool {
    bytes.starts_with(&MAGIC)
}

/// Opens a file as its last edit left it.
///
/// # Errors
///
/// Bytes that are no such file, and a whole file whose circuits break a rule of the model. A damaged file opens, with
/// what is missing in [`Opened::losses`].
pub fn open(bytes: &[u8]) -> Result<Opened, Error> {
    read(bytes, None).map(|c| c.opened)
}

/// Opens a file as edit number `edit` left it.
///
/// # Errors
///
/// As [`open`], and an edit that the file does not have.
pub fn open_at(bytes: &[u8], edit: i64) -> Result<Opened, Error> {
    read(bytes, Some(edit)).map(|c| c.opened)
}

/// Brings a file to hold `library`, and appends what differs as one edit. Without a difference the bytes are the same.
///
/// # Errors
///
/// As [`open`] and [`create`], a damaged file, and a change to an object that a newer version wrote.
pub fn update(bytes: &[u8], library: &Library) -> Result<Vec<u8>, Error> {
    library.check()?;
    let now = read(bytes, None)?;
    if !now.opened.losses.is_empty() {
        return Err(Error::Damaged(now.opened.losses));
    }
    unread_unchanged(library, &now.opened.library)?;
    let wanted: BTreeMap<Key, Option<Vec<u8>>> = wanted(library, &now.held)?.into_iter().collect();
    let mut changes: Vec<Change> = Vec::new();
    // Records that are no object here have no place in a library: they stay
    let gone = now
        .held
        .iter()
        .filter(|(k, h)| h.order.is_some() && !wanted.contains_key(k));
    changes.extend(gone.map(|(k, _)| (*k, None)));
    let is_new = |k: &Key, v: &Option<Vec<u8>>| now.held.get(k).map(|h| &h.bytes) != v.as_ref();
    changes.extend(wanted.into_iter().filter(|(k, v)| is_new(k, v)));
    if changes.is_empty() {
        return Ok(bytes.to_vec());
    }
    let guarded = |k: &Key| now.held.get(k).is_some_and(|h| h.guarded);
    if let Some((k, _)) = changes.iter().find(|(k, v)| v.is_some() && guarded(k)) {
        let what = if k.class == Class::Sheet as u16 {
            "sheet"
        } else {
            "circuit"
        };
        return Err(Error::Newer {
            name: format!("{what} {:08x}", k.id.0),
        });
    }

    if matches!(now.fit, Fit::Apart | Fit::Unstated) {
        return Err(Error::Apart);
    }

    let store = MemPieces::<u64>::new();
    let mut sink = store.create_whole(&0).map_err(tape)?;
    sink.write_all(bytes).map_err(tape)?;
    drop(sink);
    let (chain, resumed) =
        PieceChain::resume_on(store.clone(), OWNER, 0, options()).map_err(tape)?;
    let mut definitions = Definitions::with_numbers(resumed.numbers);
    let track = if now.fit == Fit::All {
        // The file keeps the fuller description: records of this version read with it, not the other way round
        definitions
            .take_items(now.definitions.iter().map(Vec::as_slice))
            .map_err(tape)?;
        let number = definitions
            .numbers()
            .track(spec(ClockNum::new(1), &OURS).id(), [0; 32]);
        number.ok_or(Error::NoCircuits)?
    } else {
        define(&mut definitions, &OURS)?
    };
    finish(
        chain,
        &store,
        &definitions,
        track,
        now.opened.edit + 1,
        &changes,
    )
}

/// Refuses a library that changed an object with fields this version cannot read: writing it would drop them.
fn unread_unchanged(library: &Library, file: &Library) -> Result<(), Error> {
    let of_file: HashMap<ObjectId, &Object> = file
        .circuits
        .iter()
        .flat_map(|c| &c.objects)
        .filter(|o| o.unread.is_some())
        .map(|o| (o.id, o))
        .collect();
    for c in &library.circuits {
        for o in &c.objects {
            let was = of_file.get(&o.id);
            if was.is_some_and(|w| *w != o) || (was.is_none() && o.unread.is_some()) {
                return Err(Error::Newer {
                    name: c.describe(o.id),
                });
            }
        }
    }
    Ok(())
}

/// What the definitions of a file say about its track.
struct Facts {
    track: TrackNum,
    definitions: Vec<Vec<u8>>,
    description: Option<Description>,
    fit: Fit,
}

fn facts(track: Option<TrackNum>, items: Vec<Vec<u8>>) -> Result<Facts, Error> {
    let track = track.ok_or(Error::NoCircuits)?;
    let mut held = Definitions::new();
    held.take_items(items.iter().map(Vec::as_slice))
        .map_err(tape)?;
    let item = held
        .get(&Slot::Track { number: track })
        .ok_or(Error::NoCircuits)?;
    let Ok(Describe::Track(TrackDef {
        items: Items::ShrinkWrap(ty),
        ..
    })) = Describe::from_ww_bytes(item)
    else {
        return Err(Error::NoCircuits);
    };
    let hash: Vec<u8> = ty.bundle.iter().flatten().collect();
    let description =
        held.bundle(&hash)
            .and_then(|(_, item)| match Describe::from_ww_bytes(item) {
                Ok(Describe::Bundle { bytes, .. }) => {
                    Description::read(&bytes.iter().flatten().collect::<Vec<u8>>(), ty.path)
                }
                _ => None,
            });
    let fit = match &description {
        _ if hash == r::SOURCE_API_HASH => Fit::Same,
        None => Fit::Unstated,
        Some(theirs) => {
            let ours = types::ours().and_then(|b| types::find(&b, ENTRY).map(|e| (b, e)));
            let (bundle, entry) =
                ours.expect("the test `ours_reads` reads the types of this version");
            types::compare((&bundle, &entry), (&theirs.bundle, &theirs.entry))
                .map_err(Error::Types)?
        }
    };
    Ok(Facts {
        track,
        description,
        fit,
        definitions: items,
    })
}

fn read(bytes: &[u8], edit: Option<i64>) -> Result<Contents, Error> {
    if bytes.len() > FILE_MAX.get() as usize {
        return Err(Error::TooLong);
    }
    let checked = OpenOptions {
        check_payloads: PayloadCheck::Always,
        state_read_max: Bytes::new(4 * FILE_MAX.get() as u64),
        ..OpenOptions::default()
    };
    let reader = TapeReader::open_with(bytes, checked).map_err(tape)?;
    let last = reader
        .pieces()
        .len()
        .checked_sub(1)
        .ok_or(Error::NoCircuits)?;
    let piece = reader.pieces().get(last).ok_or(Error::NoCircuits)?;
    let mut losses = Vec::new();
    if piece.close.is_none()
        || piece.tail.is_none()
        || piece.cut.is_some()
        || !piece.gaps.is_empty()
    {
        losses.push("the file is cut or damaged: edits at its end may be missing".to_owned());
    }

    let definitions = reader.definitions_at(last, u64::MAX).map_err(tape)?;
    let number = definitions.track_number(spec(ClockNum::new(1), &OURS).id(), [0; 32]);
    let facts = facts(number, definitions.items())?;
    // Every edit is one group, so an edit ends where the first record of a later one starts
    let of_track =
        |e: &StateEntry| matches!(e.slot, Slot::Keyed { track, .. } if track == facts.track);
    let entries = reader.state_entries(last).map_err(tape)?;
    let ticks = || {
        entries
            .iter()
            .filter(|(_, e)| of_track(e))
            .map(|(i, _)| (i.first_tick, i.offset))
    };
    let newest = ticks().map(|(t, _)| t).max().ok_or(Error::NoCircuits)?;
    let edit = edit.unwrap_or(newest);
    if !ticks().any(|(t, _)| t == edit) {
        return Err(Error::NoEdit(edit));
    }
    let end = ticks()
        .filter(|(t, _)| *t > edit)
        .map(|(_, at)| at)
        .min()
        .unwrap_or(u64::MAX);

    let keys = reader.keys_at(last, facts.track, b"", end).map_err(tape)?;
    if !keys.lost.is_empty() || !definitions.lost.is_empty() {
        let blocks = keys.lost.len() + definitions.lost.len();
        losses.push(format!("{blocks} blocks of the file do not read: objects are missing or older than the last edit"));
    }
    if !definitions.is_whole() && definitions.lost.is_empty()
        || !keys.uncovered.is_empty()
        || keys.spent
        || keys.not_carried
    {
        losses.push(
            "a stretch of the file does not read: objects are missing or older than the last edit"
                .to_owned(),
        );
    }
    if keys.items.len() > OBJECTS_MAX {
        let of = "the file".to_owned();
        let what = format!("more than {OBJECTS_MAX} objects");
        return Err(Error::Model(ModelError::Limit { of, what }));
    }
    let mut b = Assembly {
        description: facts.description,
        fit: facts.fit,
        losses,
        notes: match facts.fit {
            Fit::Apart | Fit::Unstated => vec![format!("{}", Error::Apart)],
            _ => Vec::new(),
        },
        held: BTreeMap::new(),
        circuits: Vec::new(),
        sheets: Vec::new(),
        objects: Vec::new(),
    };
    for (key, item) in &keys.items {
        if let Some(value) = item.keyed().and_then(|k| k.value) {
            b.take(key, value);
        }
    }
    let (held, mut opened) = b.finish(edit);
    match opened.library.check() {
        Err(e) if opened.losses.is_empty() => return Err(e.into()),
        Err(e) => opened.losses.push(e.to_string()),
        Ok(()) => {}
    }
    Ok(Contents {
        opened,
        held,
        definitions: facts.definitions,
        fit: facts.fit,
    })
}

/// Puts the records of a file together to circuits.
struct Assembly {
    description: Option<Description>,
    fit: Fit,
    losses: Vec<String>,
    notes: Vec<String>,
    held: BTreeMap<Key, Held>,
    circuits: Vec<(i64, Circuit)>,
    sheets: Vec<(i64, ScopeId, Sheet)>,
    objects: Vec<(i64, ScopeId, Object)>,
}

impl Assembly {
    fn take(&mut self, key: &[u8], value: &[u8]) {
        let Some(key) = Key::from_bytes(key).filter(|k| k.branch == 0) else {
            self.notes
                .push("a record with a key of another form is left out".to_owned());
            return;
        };
        let scope = u32::try_from(key.id.0).map(ScopeId);
        let mut guarded = false;
        let order = match (EntryOwned::from_ww_bytes_owned(value), scope) {
            (Ok(EntryOwned::Circuit(c)), Ok(id)) if key.class == Class::Circuit as u16 => {
                guarded = self
                    .unread(value, &EntryOwned::Circuit(c.clone()))
                    .is_some();
                let circuit = Circuit {
                    id,
                    name: c.name,
                    title: c.title,
                    doc: c.doc,
                    remark: c.remark,
                    aside: c.aside,
                    ..Circuit::default()
                };
                self.circuits.push((c.order, circuit));
                Some(c.order)
            }
            (Ok(EntryOwned::Sheet(s)), Ok(id)) if key.class == Class::Sheet as u16 => {
                guarded = self.unread(value, &EntryOwned::Sheet(s.clone())).is_some();
                let (order, circuit) = (s.order, ScopeId(s.circuit));
                match convert::unpack_sheet(id, s) {
                    Ok(sheet) => self.sheets.push((order, circuit, sheet)),
                    Err(cause) => self.losses.push(format!("sheet {id} holds {cause}")),
                }
                Some(order)
            }
            (Ok(EntryOwned::Object(o)), _) => self.object(&key, value, o),
            (Ok(EntryOwned::Unknown(_)), _) if self.fit.can_hide() => {
                self.notes.push(format!(
                    "record {} is of a kind only a newer version knows",
                    key.id
                ));
                None
            }
            _ => {
                self.losses.push(format!("record {} does not read", key.id));
                None
            }
        };
        let bytes = value.to_vec();
        if guarded {
            self.notes.push(format!(
                "circuit or sheet {:08x} has fields that only a newer version knows",
                key.id.0
            ));
        }
        self.held.insert(
            key,
            Held {
                bytes,
                order,
                guarded,
            },
        );
    }

    /// What the types here miss of a record: the whole as its writer named it.
    fn unread(&self, value: &[u8], known: &EntryOwned) -> Option<serde_json::Value> {
        if !self.fit.can_hide() {
            return None;
        }
        let show = |record: &[u8]| self.description.as_ref().and_then(|d| d.show(record));
        let again = known.to_ww_bytes_owned().ok();
        match show(value) {
            Some(whole) => {
                (again.as_deref().and_then(show).as_ref() != Some(&whole)).then_some(whole)
            }
            // Without a description to compare with, only the same bytes prove that nothing is missing
            None => (again.as_deref() != Some(value)).then_some(serde_json::Value::Null),
        }
    }

    fn object(&mut self, key: &Key, value: &[u8], record: r::ObjectOwned) -> Option<i64> {
        let order = record.order;
        let name = record.name.clone();
        let show = |a: &Assembly| a.description.as_ref().and_then(|d| d.show(value));
        let kind = || {
            show(self)
                .as_ref()
                .and_then(shown::kind)
                .unwrap_or_else(|| "unknown".to_owned())
        };
        let mut object = match convert::unpack(key.id, key.class, record.clone(), kind) {
            Ok(o) => o,
            // An expression with a step of a newer version: the object is kept, but none of its fields are read
            Err(Mismatch::Kind) => {
                let kind = show(self)
                    .as_ref()
                    .and_then(shown::kind)
                    .unwrap_or_else(|| "unknown".to_owned());
                let mut o = Object::new(Body::Unknown {
                    kind,
                    class: key.class,
                });
                o.id = key.id;
                o.name = name;
                o.within = record.within.map(ObjectId);
                o
            }
            Err(cause) => {
                self.losses
                    .push(format!("object {name:?} ({}) holds {cause}", key.id));
                return Some(order);
            }
        };
        let whole = self.unread(value, &EntryOwned::Object(record.clone()));
        let same = convert::pack(&object, order).is_ok_and(|again| again == record);
        if whole.is_some() || !same {
            let shown = whole
                .filter(|w| !w.is_null())
                .or_else(|| show(self))
                .map_or_else(String::new, |w| w.to_string());
            object.unread = Some(Unread {
                shown,
                record: value.to_vec(),
            });
        }
        self.objects.push((order, key.scope, object));
        Some(order)
    }

    fn finish(mut self, edit: i64) -> (BTreeMap<Key, Held>, Opened) {
        self.circuits.sort_by_key(|(order, c)| (*order, c.id));
        self.sheets.sort_by_key(|(order, _, s)| (*order, s.id));
        self.objects.sort_by_key(|(order, _, o)| (*order, o.id));
        let mut circuits: Vec<Circuit> = self.circuits.into_iter().map(|(_, c)| c).collect();
        let mut losses = self.losses;
        // The circuit of each scope, and the sheet where it is one
        let mut places: HashMap<ScopeId, (usize, Option<ScopeId>)> = circuits
            .iter()
            .enumerate()
            .map(|(i, c)| (c.id, (i, None)))
            .collect();
        for (_, circuit, sheet) in self.sheets {
            match places.get(&circuit).copied().filter(|(_, s)| s.is_none()) {
                // A circuit and a sheet with one id stay two things, so that the check names both
                Some((i, _)) => {
                    places.entry(sheet.id).or_insert((i, Some(sheet.id)));
                    if let Some(c) = circuits.get_mut(i) {
                        c.sheets.push(sheet);
                    }
                }
                None => losses.push(format!(
                    "sheet {:?} belongs to circuit {circuit}, which is missing",
                    sheet.name
                )),
            }
        }
        let mut lost: BTreeMap<ScopeId, usize> = BTreeMap::new();
        for (_, scope, mut object) in self.objects {
            match places.get(&scope).copied() {
                Some((i, sheet)) => {
                    object.sheet = sheet;
                    if let Some(c) = circuits.get_mut(i) {
                        c.objects.push(object);
                    }
                }
                None => *lost.entry(scope).or_default() += 1,
            }
        }
        losses
            .extend(lost.iter().map(|(s, n)| {
                format!("{n} objects lie in circuit or sheet {s}, which is missing")
            }));
        let opened = Opened {
            library: Library { circuits },
            edit,
            losses,
            notes: self.notes,
        };
        (self.held, opened)
    }
}

#[cfg(test)]
mod tests;
