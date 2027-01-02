//! What a layer of a board is for, whatever the tool that drew the board calls it. Every item of a [`Layout`] names
//! its [`Layer`] with its [`LayerRole`]: checks ask for the role and the side, messages print the source's own name.
//!
//! [`Layout`]: crate::layout::Layout

use serde::{Deserialize, Serialize};
use std::fmt;
use std::sync::Arc;

/// Front or back of the board
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Side {
    Front,
    Back,
}

impl Side {
    pub const BOTH: [Side; 2] = [Side::Front, Side::Back];

    pub fn other(self) -> Side {
        match self {
            Side::Front => Side::Back,
            Side::Back => Side::Front,
        }
    }
}

/// How deep a copper layer lies: [`Depth::TOP`], the inner layers by number from the top, [`Depth::BOTTOM`]. The
/// numbers only give the order: an importer may leave some out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Depth(u16);

impl Depth {
    pub const TOP: Depth = Depth(0);
    pub const BOTTOM: Depth = Depth(u16::MAX);

    /// The inner layer `number`, 1 for the first below the top; `None` for 0 and beyond what a board can have
    pub fn inner(number: u16) -> Option<Depth> {
        (number > 0 && number < u16::MAX).then_some(Depth(number))
    }

    /// The layer at `index` of a board with `count` copper layers, counted from the top. A board with one copper
    /// layer has it at the top.
    pub fn nth(index: usize, count: usize) -> Option<Depth> {
        match index {
            0 => Some(Depth::TOP),
            i if i + 1 == count => Some(Depth::BOTTOM),
            i if i < count => Depth::inner(u16::try_from(i).ok()?),
            _ => None,
        }
    }

    /// The side of an outer layer
    pub fn side(self) -> Option<Side> {
        match self {
            Depth::TOP => Some(Side::Front),
            Depth::BOTTOM => Some(Side::Back),
            _ => None,
        }
    }

    /// The number of an inner layer
    pub fn inner_number(self) -> Option<u16> {
        self.side().is_none().then_some(self.0)
    }
}

/// What a layer holds, without its side
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum LayerKind {
    Copper,
    /// Solder mask: what is drawn is an opening in it
    Mask,
    /// Solder paste: what is drawn is an opening in the stencil
    Paste,
    Silk,
    Courtyard,
    /// Fabrication drawing: bodies, pin 1, designators
    Fab,
    /// The board's edge and its cutouts
    Outline,
    /// Any other layer: glue, drawings, notes, a user's own
    Other,
}

/// What a layer holds and where: copper by its depth, the layers on the outside by their side
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum LayerRole {
    Copper(Depth),
    Mask(Side),
    Paste(Side),
    Silk(Side),
    Courtyard(Side),
    Fab(Side),
    Outline,
    Other,
}

impl LayerRole {
    /// The role of an outside layer of this kind on a side; the kinds without a side stay as they are
    pub fn on(kind: LayerKind, side: Side) -> LayerRole {
        match (kind, side) {
            (LayerKind::Copper, Side::Front) => LayerRole::Copper(Depth::TOP),
            (LayerKind::Copper, Side::Back) => LayerRole::Copper(Depth::BOTTOM),
            (LayerKind::Mask, s) => LayerRole::Mask(s),
            (LayerKind::Paste, s) => LayerRole::Paste(s),
            (LayerKind::Silk, s) => LayerRole::Silk(s),
            (LayerKind::Courtyard, s) => LayerRole::Courtyard(s),
            (LayerKind::Fab, s) => LayerRole::Fab(s),
            (LayerKind::Outline, _) => LayerRole::Outline,
            (LayerKind::Other, _) => LayerRole::Other,
        }
    }

    pub fn kind(self) -> LayerKind {
        match self {
            LayerRole::Copper(_) => LayerKind::Copper,
            LayerRole::Mask(_) => LayerKind::Mask,
            LayerRole::Paste(_) => LayerKind::Paste,
            LayerRole::Silk(_) => LayerKind::Silk,
            LayerRole::Courtyard(_) => LayerKind::Courtyard,
            LayerRole::Fab(_) => LayerKind::Fab,
            LayerRole::Outline => LayerKind::Outline,
            LayerRole::Other => LayerKind::Other,
        }
    }

    /// The side of a layer on the outside; `None` for inner copper, the outline and other layers
    pub fn side(self) -> Option<Side> {
        match self {
            LayerRole::Copper(d) => d.side(),
            LayerRole::Mask(s)
            | LayerRole::Paste(s)
            | LayerRole::Silk(s)
            | LayerRole::Courtyard(s)
            | LayerRole::Fab(s) => Some(s),
            LayerRole::Outline | LayerRole::Other => None,
        }
    }

    /// How deep a copper layer lies
    pub fn depth(self) -> Option<Depth> {
        match self {
            LayerRole::Copper(d) => Some(d),
            _ => None,
        }
    }
}

/// A layer of the board as its items name it
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Layer {
    pub role: LayerRole,
    /// The source's own name (`F.Cu`, `TOP`, `signal_2`), for messages
    pub name: Arc<str>,
}

impl Layer {
    pub fn new(name: &str, role: LayerRole) -> Layer {
        Layer {
            role,
            name: name.into(),
        }
    }

    /// Whether it is the layer of this kind on the outside of a side
    pub fn is(&self, kind: LayerKind, side: Side) -> bool {
        self.role.kind() == kind && self.role.side() == Some(side)
    }

    pub fn kind(&self) -> LayerKind {
        self.role.kind()
    }

    pub fn is_copper(&self) -> bool {
        self.kind() == LayerKind::Copper
    }

    pub fn side(&self) -> Option<Side> {
        self.role.side()
    }
}

impl fmt::Display for Layer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.name)
    }
}

/// Which layers a [`LayerSet`] stands for
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Covers {
    One(LayerRole),
    /// Both outside layers of the kind
    Outer(LayerKind),
    /// Every layer of the kind, the inner ones too
    Every(LayerKind),
}

/// An entry in the layer list of a pad or a zone: one layer, or several under one name (`*.Cu`)
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct LayerSet {
    pub covers: Covers,
    /// The source's own name
    pub name: Arc<str>,
}

impl LayerSet {
    pub fn new(name: &str, covers: Covers) -> LayerSet {
        LayerSet {
            covers,
            name: name.into(),
        }
    }

    pub fn kind(&self) -> LayerKind {
        match self.covers {
            Covers::One(role) => role.kind(),
            Covers::Outer(kind) | Covers::Every(kind) => kind,
        }
    }

    pub fn holds(&self, role: LayerRole) -> bool {
        match self.covers {
            Covers::One(own) => own == role,
            Covers::Outer(kind) => role.kind() == kind && role.side().is_some(),
            Covers::Every(kind) => role.kind() == kind,
        }
    }
}

impl From<Layer> for LayerSet {
    fn from(l: Layer) -> LayerSet {
        LayerSet {
            covers: Covers::One(l.role),
            name: l.name,
        }
    }
}

impl fmt::Display for LayerSet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.name)
    }
}

const KINDS: [(LayerKind, &str); 8] = [
    (LayerKind::Copper, "copper"),
    (LayerKind::Mask, "mask"),
    (LayerKind::Paste, "paste"),
    (LayerKind::Silk, "silk"),
    (LayerKind::Courtyard, "courtyard"),
    (LayerKind::Fab, "fab"),
    (LayerKind::Outline, "outline"),
    (LayerKind::Other, "other"),
];

impl LayerKind {
    /// The word for it in a dump
    pub fn slug(self) -> &'static str {
        KINDS[self as usize].1
    }

    fn from_slug(slug: &str) -> Option<LayerKind> {
        KINDS.iter().find(|(_, s)| *s == slug).map(|(k, _)| *k)
    }
}

/// `copper:top`, `copper:2`, `mask:back`, `outline`
impl LayerRole {
    /// How a dump writes it: `copper:front`, `copper:2`, `mask:back`, `outline`. A message names a [`Layer`], which
    /// has the source's own name.
    pub fn dumped(self) -> String {
        let kind = self.kind().slug();
        let inner = self.depth().and_then(Depth::inner_number);
        match (self.side(), inner) {
            (Some(Side::Front), _) => format!("{kind}:front"),
            (Some(Side::Back), _) => format!("{kind}:back"),
            (None, Some(n)) => format!("{kind}:{n}"),
            (None, None) => kind.to_owned(),
        }
    }

    /// The role a dump writes this way
    pub fn parse(text: &str) -> Option<LayerRole> {
        let (kind, place) = match text.split_once(':') {
            Some((k, p)) => (LayerKind::from_slug(k)?, Some(p)),
            None => (LayerKind::from_slug(text)?, None),
        };
        let role = match place {
            None => LayerRole::on(kind, Side::Front),
            Some("front") => LayerRole::on(kind, Side::Front),
            Some("back") => LayerRole::on(kind, Side::Back),
            Some(n) if kind == LayerKind::Copper => {
                LayerRole::Copper(Depth::inner(n.parse().ok()?)?)
            }
            Some(_) => return None,
        };
        // A side where there is one, and none where there is not
        (role.side().is_none()
            == (place.is_none() || role.depth().is_some_and(|d| d.side().is_none())))
        .then_some(role)
    }
}

impl Covers {
    /// How a dump writes it: as [`LayerRole::dumped`], `outer:copper` or `every:mask`
    pub fn dumped(self) -> String {
        match self {
            Covers::One(role) => role.dumped(),
            Covers::Outer(kind) => format!("outer:{}", kind.slug()),
            Covers::Every(kind) => format!("every:{}", kind.slug()),
        }
    }

    /// What a dump writes this way
    pub fn parse(text: &str) -> Option<Covers> {
        match text.split_once(':') {
            Some(("outer", kind)) => LayerKind::from_slug(kind).map(Covers::Outer),
            Some(("every", kind)) => LayerKind::from_slug(kind).map(Covers::Every),
            _ => LayerRole::parse(text).map(Covers::One),
        }
    }
}

/// Whether a layer list has the layer of this role
pub fn holds(list: &[LayerSet], role: LayerRole) -> bool {
    list.iter().any(|l| l.holds(role))
}

/// Whether a layer list has any layer of this kind
pub fn has(list: &[LayerSet], kind: LayerKind) -> bool {
    list.iter().any(|l| l.kind() == kind)
}

/// The names of a layer list, as the source writes them
pub fn names(list: &[LayerSet]) -> Vec<&str> {
    list.iter().map(|l| &*l.name).collect()
}

/// KiCad's layer names, the one place that knows them: what its reader goes by, and the names of a layer that its
/// source does not name. The canonical dump states a role only where the name does not already say it here.
pub mod kicad {
    use super::*;
    use crate::layout::StackupRole;

    fn kind_of(name: &str) -> Option<LayerKind> {
        Some(match name {
            "Cu" => LayerKind::Copper,
            "Mask" => LayerKind::Mask,
            "Paste" => LayerKind::Paste,
            "SilkS" | "Silkscreen" => LayerKind::Silk,
            "CrtYd" | "Courtyard" => LayerKind::Courtyard,
            "Fab" => LayerKind::Fab,
            _ => return None,
        })
    }

    /// The role of the layer `name`; [`LayerRole::Other`] for one without a role in the model
    pub fn role(name: &str) -> LayerRole {
        if name == "Edge.Cuts" {
            return LayerRole::Outline;
        }
        let Some((place, what)) = name.split_once('.') else {
            return LayerRole::Other;
        };
        let inner = || {
            let number = place.strip_prefix("In")?.parse().ok()?;
            (what == "Cu").then_some(LayerRole::Copper(Depth::inner(number)?))
        };
        let side = match place {
            "F" => Side::Front,
            "B" => Side::Back,
            _ => return inner().unwrap_or(LayerRole::Other),
        };
        kind_of(what).map_or(LayerRole::Other, |k| LayerRole::on(k, side))
    }

    /// The layer `name`
    pub fn layer(name: &str) -> Layer {
        Layer::new(name, role(name))
    }

    /// What an entry of a layer list covers, wildcards (`*.Cu`, `F&B.Cu`) included
    pub fn covers(name: &str) -> Covers {
        let several = name.split_once('.').and_then(|(place, what)| {
            let kind = kind_of(what)?;
            match place {
                "*" => Some(Covers::Every(kind)),
                "F&B" => Some(Covers::Outer(kind)),
                _ => None,
            }
        });
        several.unwrap_or_else(|| Covers::One(role(name)))
    }

    /// The entry `name` of a layer list
    pub fn layer_set(name: &str) -> LayerSet {
        LayerSet::new(name, covers(name))
    }

    /// The layers a list names
    pub fn layer_sets(names: &[&str]) -> Vec<LayerSet> {
        names.iter().map(|n| layer_set(n)).collect()
    }

    /// What a stackup line is, by its name and its type (`core`, `prepreg`, `copper`, `Top Solder Mask`)
    pub fn stackup_role(name: &str, kind: &str) -> StackupRole {
        match role(name) {
            LayerRole::Other
                if matches!(kind, "core" | "prepreg") || name.starts_with("dielectric") =>
            {
                StackupRole::Dielectric
            }
            role => StackupRole::Layer(role),
        }
    }

    /// KiCad's name of a role; `None` for [`LayerRole::Other`]
    pub fn name(role: LayerRole) -> Option<String> {
        if role == LayerRole::Outline {
            return Some("Edge.Cuts".into());
        }
        if let Some(n) = role.depth().and_then(Depth::inner_number) {
            return Some(format!("In{n}.Cu"));
        }
        let what = match role.kind() {
            LayerKind::Copper => "Cu",
            LayerKind::Mask => "Mask",
            LayerKind::Paste => "Paste",
            LayerKind::Silk => "SilkS",
            LayerKind::Courtyard => "CrtYd",
            LayerKind::Fab => "Fab",
            LayerKind::Outline | LayerKind::Other => return None,
        };
        let place = match role.side()? {
            Side::Front => "F",
            Side::Back => "B",
        };
        Some(format!("{place}.{what}"))
    }

    /// The layer of an outside or copper role under KiCad's name, for a board whose source names none
    pub fn named(role: LayerRole) -> Layer {
        Layer::new(&name(role).unwrap_or_default(), role)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn depths() {
        let of = |count: usize| -> Vec<Depth> {
            (0..count).filter_map(|i| Depth::nth(i, count)).collect()
        };
        assert_eq!(of(1), [Depth::TOP]);
        assert_eq!(of(2), [Depth::TOP, Depth::BOTTOM]);
        let four = of(4);
        assert!(four.is_sorted() && four[1].inner_number() == Some(1));
        assert_eq!(four[2].side(), None);
        assert_eq!(Depth::nth(4, 4), None);
        assert_eq!((Depth::inner(0), Depth::inner(u16::MAX)), (None, None));
    }

    #[test]
    fn kicad_names_round_trip() {
        for name in [
            "F.Cu",
            "In1.Cu",
            "In30.Cu",
            "B.Cu",
            "F.Mask",
            "B.Paste",
            "F.SilkS",
            "B.CrtYd",
            "F.Fab",
            "Edge.Cuts",
        ] {
            let layer = kicad::layer(name);
            assert_eq!(kicad::name(layer.role).as_deref(), Some(name));
            assert_eq!(layer.to_string(), name);
        }
        for name in [
            "Dwgs.User",
            "F.Adhes",
            "Margin",
            "User.1",
            "In0.Cu",
            "In1.Mask",
            "Inx.Cu",
            "",
        ] {
            assert_eq!(kicad::role(name), LayerRole::Other, "{name}");
        }
    }

    #[test]
    fn words_round_trip() {
        let sides = Side::BOTH.map(|s| KINDS.map(|(k, _)| LayerRole::on(k, s)));
        let inner = [LayerRole::Copper(Depth(7))];
        for role in sides.concat().into_iter().chain(inner) {
            assert_eq!(LayerRole::parse(&role.dumped()), Some(role), "{role:?}");
        }
        for bad in [
            "copper",
            "copper:0",
            "mask",
            "mask:3",
            "outline:front",
            "x:front",
            "",
        ] {
            assert_eq!(LayerRole::parse(bad), None, "{bad}");
        }
        for c in [
            Covers::Outer(LayerKind::Copper),
            Covers::Every(LayerKind::Mask),
        ] {
            assert_eq!(Covers::parse(&c.dumped()), Some(c));
        }
    }

    #[test]
    fn lists_of_layers() {
        let inner = kicad::role("In1.Cu");
        let (top, bottom) = (kicad::role("F.Cu"), kicad::role("B.Cu"));
        let on = |names: &[&str]| {
            let list = kicad::layer_sets(names);
            [top, inner, bottom].map(|r| holds(&list, r))
        };
        assert_eq!(on(&["*.Cu", "*.Mask"]), [true; 3]);
        assert_eq!(on(&["F&B.Cu"]), [true, false, true]);
        assert_eq!(on(&["F.Cu", "F.Mask"]), [true, false, false]);
        let mask = kicad::layer_sets(&["*.Mask"]);
        assert!(has(&mask, LayerKind::Mask) && !has(&mask, LayerKind::Copper));
        assert!(holds(&mask, LayerRole::Mask(Side::Back)) && !holds(&mask, top));
    }
}
