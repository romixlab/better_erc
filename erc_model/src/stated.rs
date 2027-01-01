//! What a board file states. A placement file gives positions and nothing else, an exchange file may leave the
//! courtyards or the stackup out, and a KiCad board gives all of it. What a file leaves out is unknown, never "none
//! there": a check names what it needs, and where that is not stated it does not run and says why.

use serde::{Deserialize, Serialize};
use std::fmt;

macro_rules! board_data {
    ($($(#[$m:meta])* $name:ident $slug:literal $what:literal $give:literal,)*) => {
        /// One kind of thing a board file can state
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        pub enum BoardData {
            $($(#[$m])* $name,)*
        }

        impl BoardData {
            pub const ALL: &'static [BoardData] = &[$(BoardData::$name),*];

            /// The word in a dump and on a command line (`via-fill`)
            pub fn slug(self) -> &'static str {
                match self { $(BoardData::$name => $slug,)* }
            }

            /// What it is, as messages say it (`the fills of the zones`)
            pub fn what(self) -> &'static str {
                match self { $(BoardData::$name => $what,)* }
            }

            /// What gives it where a file lacks it
            pub fn give(self) -> &'static str {
                match self { $(BoardData::$name => $give,)* }
            }
        }
    };
}

board_data! {
    /// Each part's designator, place, rotation and side
    Positions "positions" "where the parts are"
        "import a board file, an IPC-2581 or ODB++ export, or a placement file",
    /// Each part's pads: number, place, shape, layers
    Pads "pads" "the pads of the parts"
        "import the board itself or its IPC-2581 or ODB++ export, not a placement file",
    /// Which net pads, tracks and vias belong to
    Nets "nets" "the nets of the pads and the copper"
        "export the board with its netlist, or import the board itself",
    /// Tracks, arcs and vias, with their layers
    Copper "copper" "the tracks and vias"
        "import the board itself or its IPC-2581 or ODB++ export, not a placement file",
    /// The copper that the zones pour, as polygons
    Fills "fills" "the copper of the filled zones"
        "fill all zones (B in KiCad's board editor), save the board and import it again",
    /// Zones as drawn: outline, priority, pad connection, rule areas
    Zones "zones" "the settings of the zones and the rule areas"
        "import the board from its own tool: exchange files carry only the finished copper",
    /// The openings in the solder mask
    Mask "mask" "the openings in the solder mask"
        "export the board with its solder mask layers, or import the board itself",
    /// The openings in the stencil
    Paste "paste" "the openings for the solder paste"
        "export the board with its solder paste layers, or import the board itself",
    Silk "silk" "the silkscreen"
        "export the board with its silkscreen layers, or import the board itself",
    /// The fabrication drawing: bodies, pin 1
    Fab "fab" "the fabrication drawing of the parts"
        "export the board with its assembly layers, or import the board itself",
    Courtyard "courtyard" "the courtyards of the parts"
        "export the board with its courtyard layers, or import the board itself",
    /// The board's edge and its cutouts
    Outline "outline" "the edge of the board"
        "draw the board's edge on its own layer and export it with the board",
    /// Thickness and material of each layer
    Stackup "stackup" "the thickness of each layer of the stackup"
        "enter the stackup in the board setup (KiCad: Board Setup, Physical Stackup) and save the board",
    /// Hole sizes, plated or not, and the layers a hole joins
    Drills "drills" "the drilled holes"
        "import the board itself, or its IPC-2581 or ODB++ export with the drill layers",
    /// Whether vias are tented, plugged, filled and capped
    ViaFill "via-fill" "how the vias are covered and filled"
        "set tenting, plugging, filling and capping in the board setup (KiCad 10), or state it in the fab notes",
    /// A footprint as its library keeps it: name, attributes, fields, settings, 3D models
    Library "library" "the footprints' library names, attributes and 3D models"
        "import the board from its own tool: exchange files do not carry library data",
    /// Texts as characters, not as the strokes they are drawn with
    Texts "texts" "the texts of the board as characters"
        "import the board from its own tool: many exchange files draw their texts as lines without the words",
    /// The part that each shape of the silkscreen belongs to. Without it the silkscreen is one drawing of the board.
    PartSilk "part-silk" "which part each shape of the silkscreen belongs to"
        "import the board itself or its IPC-2581 export: an ODB++ job does not say it",
}

impl BoardData {
    pub fn from_slug(slug: &str) -> Option<BoardData> {
        BoardData::ALL.iter().copied().find(|d| d.slug() == slug)
    }

    fn bit(self) -> u32 {
        1 << self as u32
    }
}

const _: () = assert!(
    BoardData::ALL.len() <= u32::BITS as usize,
    "one bit for each kind"
);

/// What one file states: the kinds of [`BoardData`] that are in it, whether or not the board has any. A file with
/// its courtyard layers and no courtyard on them states them; a placement file does not.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stated(u32);

impl Stated {
    pub fn of(data: &[BoardData]) -> Stated {
        data.iter().copied().collect()
    }

    /// Everything a board can state
    pub fn all() -> Stated {
        Stated::of(BoardData::ALL)
    }

    pub fn has(self, data: BoardData) -> bool {
        self.0 & data.bit() != 0
    }

    pub fn insert(&mut self, data: BoardData) {
        self.0 |= data.bit();
    }

    pub fn remove(&mut self, data: BoardData) {
        self.0 &= !data.bit();
    }

    /// What is stated, in the order of [`BoardData::ALL`]
    pub fn iter(self) -> impl Iterator<Item = BoardData> {
        BoardData::ALL.iter().copied().filter(move |d| self.has(*d))
    }
}

impl FromIterator<BoardData> for Stated {
    fn from_iter<I: IntoIterator<Item = BoardData>>(data: I) -> Stated {
        let mut out = Stated::default();
        data.into_iter().for_each(|d| out.insert(d));
        out
    }
}

/// The slugs, separated by commas
impl fmt::Display for Stated {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let slugs: Vec<&str> = self.iter().map(BoardData::slug).collect();
        f.write_str(&slugs.join(","))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs_and_sets() {
        for d in BoardData::ALL {
            assert_eq!(BoardData::from_slug(d.slug()), Some(*d));
        }
        let mut s = Stated::of(&[BoardData::Fills, BoardData::Positions]);
        assert_eq!(s.to_string(), "positions,fills");
        assert!(s.has(BoardData::Fills) && !s.has(BoardData::Courtyard));
        s.remove(BoardData::Fills);
        assert_eq!(s, Stated::of(&[BoardData::Positions]));
        assert_eq!(Stated::all().iter().count(), BoardData::ALL.len());
    }
}
