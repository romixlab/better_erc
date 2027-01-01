//! The limits that board makers state on their pages, each read on 1 Jan 2027. A limit that a page does not state is
//! `None`, and nothing is compared with it.

/// The limits of the copper up to a weight
#[derive(Clone, Copy, Debug)]
pub(super) struct Copper {
    /// The thickest copper they hold for, µm
    pub upto_um: f64,
    pub track: f64,
    pub gap: f64,
    /// The copper around the hole of a pin
    pub ring: Option<f64>,
}

const fn copper(upto_um: f64, track: f64, gap: f64, ring: Option<f64>) -> Copper {
    Copper {
        upto_um,
        track,
        gap,
        ring,
    }
}

/// What a fab makes of boards with a number of copper layers, mm
#[derive(Clone, Copy, Debug)]
pub(super) struct Fab {
    /// The word of the setting `fab`
    pub word: &'static str,
    pub name: &'static str,
    /// Where the limits stand
    pub page: &'static str,
    /// The most copper layers they hold for
    pub layers_max: usize,
    /// The outside copper, the thinnest first
    pub outer: &'static [Copper],
    /// The inner copper, empty where it has the limits of the outside
    pub inner: &'static [Copper],
    /// The smallest track and gap between the balls of a BGA
    pub bga: Option<f64>,
    pub via_drill: Option<f64>,
    pub via_ring: Option<f64>,
    pub pin_drill: Option<f64>,
    /// A smaller drill, and the thickest board it is made in
    pub thin: Option<(f64, f64)>,
    /// A round hole without plating
    pub bare_drill: Option<f64>,
    pub slot: Option<f64>,
    pub bare_slot: Option<f64>,
    /// By how much the drill is wider than the finished plated hole, where the limits count from the drill
    pub oversize: f64,
    /// The deepest plated hole, in widths of it
    pub aspect: Option<f64>,
    pub web: Option<f64>,
    /// The radius of the tool around the board and in its openings
    pub edge_radius: Option<f64>,
    pub cutout_radius: Option<f64>,
}

/// No limit at all
const NONE: Fab = Fab {
    word: "own",
    name: "",
    page: "",
    layers_max: usize::MAX,
    outer: &[],
    inner: &[],
    bga: None,
    via_drill: None,
    via_ring: None,
    pin_drill: None,
    thin: None,
    bare_drill: None,
    slot: None,
    bare_slot: None,
    oversize: 0.0,
    aspect: None,
    web: None,
    edge_radius: None,
    cutout_radius: None,
};

/// Rigid boards; the ring is the absolute minimum
const JLCPCB: Fab = Fab {
    word: "jlcpcb",
    name: "JLCPCB",
    page: "https://jlcpcb.com/capabilities/pcb-capabilities",
    layers_max: 2,
    outer: &[
        copper(35.0, 0.10, 0.10, Some(0.18)),
        copper(70.0, 0.16, 0.16, Some(0.254)),
        copper(87.5, 0.20, 0.20, Some(0.254)),
        copper(122.5, 0.25, 0.25, Some(0.254)),
        copper(157.5, 0.30, 0.30, Some(0.254)),
    ],
    via_drill: Some(0.15),
    via_ring: Some(0.05),
    pin_drill: Some(0.15),
    thin: Some((0.1, 1.0)),
    bare_drill: Some(0.5),
    slot: Some(0.5),
    bare_slot: Some(1.0),
    web: Some(0.10),
    ..NONE
};

/// The column of the standard service
const PCBWAY: Fab = Fab {
    word: "pcbway",
    name: "PCBWay",
    page: "https://www.pcbway.com/capabilities.html",
    outer: &[
        copper(18.0, 0.1016, 0.127, Some(0.254)),
        copper(35.0, 0.127, 0.1524, Some(0.254)),
        copper(70.0, 0.1778, 0.2032, Some(0.254)),
        copper(105.0, 0.254, 0.3048, Some(0.254)),
    ],
    inner: &[
        copper(18.0, 0.1016, 0.1016, Some(0.254)),
        copper(35.0, 0.1016, 0.127, Some(0.254)),
        copper(70.0, 0.1524, 0.2032, Some(0.254)),
        copper(105.0, 0.2032, 0.2794, Some(0.254)),
    ],
    via_drill: Some(0.2),
    via_ring: Some(0.127),
    pin_drill: Some(0.2),
    slot: Some(0.5),
    bare_slot: Some(0.8),
    aspect: Some(8.0),
    web: Some(0.1016),
    ..NONE
};

const OSHPARK: Fab = Fab {
    word: "oshpark",
    name: "OSH Park",
    page: "https://docs.oshpark.com/services/two-layer/",
    layers_max: 2,
    outer: &[copper(35.0, 0.1524, 0.1524, Some(0.127))],
    via_drill: Some(0.254),
    via_ring: Some(0.127),
    pin_drill: Some(0.254),
    bare_drill: Some(0.254),
    slot: Some(0.508),
    bare_slot: Some(0.508),
    web: Some(0.1016),
    edge_radius: Some(0.86),
    cutout_radius: Some(0.505),
    ..NONE
};

const OSHPARK_4: Fab = Fab {
    page: "https://docs.oshpark.com/services/four-layer/",
    layers_max: 4,
    outer: &[copper(35.0, 0.127, 0.127, Some(0.1016))],
    via_ring: Some(0.1016),
    ..OSHPARK
};

/// The classification table of 7 May 2024: pattern class 9 and drill class E, the finest made. Rings and depths count
/// from the drill, which is 0.1 mm wider than the finished plated hole.
const EUROCIRCUITS: Fab = Fab {
    word: "eurocircuits",
    name: "Eurocircuits",
    page: "https://www.eurocircuits.com/pcb-design-guidelines-classification/",
    outer: &[copper(f64::MAX, 0.09, 0.09, Some(0.10))],
    via_drill: Some(0.10),
    via_ring: Some(0.10),
    pin_drill: Some(0.10),
    bare_drill: Some(0.20),
    oversize: 0.10,
    aspect: Some(8.0),
    ..NONE
};

/// Boards with 35 µm copper and a gold finish; `aisler-hasl` holds the coarser ones with tin
const AISLER: Fab = Fab {
    word: "aisler",
    name: "AISLER",
    page: "https://community.aisler.net/t/2-layer-1-6mm-35-m-enig-design-rules/3732",
    layers_max: 2,
    outer: &[copper(35.0, 0.125, 0.125, Some(0.2))],
    via_drill: Some(0.25),
    via_ring: Some(0.1),
    pin_drill: Some(0.5),
    slot: Some(0.7),
    bare_slot: Some(0.8),
    web: Some(0.1),
    ..NONE
};

/// Each fab, a row for each number of copper layers with limits of its own, the fewest first
pub(super) const FABS: &[Fab] = &[
    NONE,
    JLCPCB,
    Fab {
        layers_max: usize::MAX,
        outer: &[
            copper(35.0, 0.09, 0.09, Some(0.15)),
            copper(70.0, 0.15, 0.15, Some(0.254)),
            copper(87.5, 0.20, 0.20, Some(0.254)),
            copper(122.5, 0.25, 0.25, Some(0.254)),
            copper(157.5, 0.30, 0.30, Some(0.254)),
        ],
        bga: Some(0.0762),
        slot: Some(0.35),
        ..JLCPCB
    },
    PCBWAY,
    OSHPARK,
    OSHPARK_4,
    Fab {
        page: "https://docs.oshpark.com/services/six-layer/",
        layers_max: usize::MAX,
        via_drill: Some(0.2032),
        pin_drill: Some(0.2032),
        bare_drill: Some(0.2032),
        ..OSHPARK_4
    },
    EUROCIRCUITS,
    Fab {
        word: "eurocircuits-pool",
        name: "Eurocircuits (class 6C)",
        outer: &[copper(f64::MAX, 0.15, 0.15, Some(0.125))],
        via_drill: Some(0.25),
        via_ring: Some(0.125),
        pin_drill: Some(0.25),
        bare_drill: Some(0.35),
        ..EUROCIRCUITS
    },
    AISLER,
    Fab {
        page: "https://community.aisler.net/t/4-layer-35-m-enig-design-rules/3733",
        layers_max: 4,
        ..AISLER
    },
    Fab {
        word: "aisler-hasl",
        name: "AISLER (HASL)",
        page: "https://community.aisler.net/t/2-layer-1-6-mm-35-m-hasl-design-rules/3735",
        outer: &[copper(35.0, 0.2, 0.15, Some(0.175))],
        via_drill: Some(0.3),
        via_ring: Some(0.2),
        pin_drill: Some(0.45),
        ..AISLER
    },
];

/// The words of the setting `fab`, `own` for none of them
pub(super) const WORDS: &[&str] = &[
    "own",
    "jlcpcb",
    "pcbway",
    "oshpark",
    "eurocircuits",
    "eurocircuits-pool",
    "aisler",
    "aisler-hasl",
];

/// The limits of a fab for a board with `layers` copper layers; `None` where it states none for that many
pub(super) fn of(word: &str, layers: usize) -> Option<&'static Fab> {
    FABS.iter()
        .find(|f| f.word == word && layers <= f.layers_max)
}

impl Fab {
    /// The limits of a copper layer. Copper of a thickness that the file does not state has those of the thinnest,
    /// which ask the least; `None` for copper thicker than the page has.
    pub fn copper(&self, outside: bool, thickness_um: Option<f64>) -> Option<&'static Copper> {
        let rows = if outside || self.inner.is_empty() {
            self.outer
        } else {
            self.inner
        };
        // Stackups round the weight: 17.5 and 18 µm are the same copper
        let fits = |c: &&Copper| thickness_um.is_none_or(|t| t <= c.upto_um * 1.05);
        rows.iter().find(fits)
    }
}
