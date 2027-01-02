//! The layers of an IPC-2581 file, what each is for, and the stackup. A layer states its function and its side; how
//! deep a copper layer lies comes from the order of the stackup.

use super::plane::{length, number};
use super::xml::Node;
use crate::notes::Notes;
use erc_model::layout::{
    Depth, Layer, LayerDef, LayerKind, LayerRole, Side, StackupLayer, StackupRole,
};
use std::collections::{BTreeMap, BTreeSet};

/// How deep groups of a stackup lie in each other at most
const GROUP_DEPTH_MAX: usize = 8;
/// The most layers of a file, and the most lines of a stackup; more is not read
const LAYERS_MAX: usize = 1_000;

/// What the vias on a layer have that is for that alone
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Treatment {
    /// Filled through
    Filled,
    /// Plugged from a side
    Plugged,
    /// Plated over
    Capped,
    /// Covered with something else than copper
    Covered(Side),
}

/// A layer of the file
pub(super) struct FileLayer<'d> {
    pub node: Node<'d>,
    pub layer: Layer,
    /// The side it is on, for the layers without a role too
    pub side: Option<Side>,
    /// What is drawn is taken away
    pub is_negative: bool,
    pub treatment: Option<Treatment>,
}

/// The layers of the file, in its order
pub(super) struct Layers<'d> {
    pub all: Vec<FileLayer<'d>>,
    by_name: BTreeMap<&'d str, usize>,
    pub stackup: Vec<StackupLayer>,
    pub thickness: Option<i64>,
}

/// The side that a `side` attribute names
fn side(node: Node<'_>) -> Option<Side> {
    match node.attr("side")?.to_ascii_uppercase().as_str() {
        "TOP" => Some(Side::Front),
        "BOTTOM" => Some(Side::Back),
        _ => None,
    }
}

fn function(node: Node<'_>) -> String {
    node.attr("layerFunction")
        .unwrap_or_default()
        .to_ascii_uppercase()
}

fn is_copper(function: &str) -> bool {
    matches!(
        function,
        "CONDUCTOR" | "SIGNAL" | "PLANE" | "MIXED" | "CONDFILM" | "CONDFOIL"
    )
}

/// The kind of a layer that is no copper
fn kind(function: &str) -> LayerKind {
    match function {
        "SOLDERMASK" => LayerKind::Mask,
        "SOLDERPASTE" | "PASTEMASK" => LayerKind::Paste,
        "SILKSCREEN" | "LEGEND" => LayerKind::Silk,
        "COURTYARD" => LayerKind::Courtyard,
        "ASSEMBLY" => LayerKind::Fab,
        "BOARD_OUTLINE" | "BOARDOUTLINE" => LayerKind::Outline,
        _ => LayerKind::Other,
    }
}

/// What a layer does to the vias on it
fn treatment(node: Node<'_>, function: &str) -> Option<Treatment> {
    let is_through = node.child("Span").is_some() || side(node).is_none();
    match function {
        "HOLEFILL" if is_through => Some(Treatment::Filled),
        "HOLEFILL" => Some(Treatment::Plugged),
        // Without a span it is the finish of a whole side
        "COATINGCOND" if node.child("Span").is_some() => Some(Treatment::Capped),
        "COATINGNONCOND" => side(node).map(Treatment::Covered),
        _ => None,
    }
}

impl<'d> Layers<'d> {
    /// The layers and the stackup below `CadData`, in the nesting of any revision
    pub fn read(
        cad: Node<'d>,
        header: Option<Node<'d>>,
        unit: f64,
        file: &str,
        notes: &mut Notes,
    ) -> Layers<'d> {
        let old = cad.child("LayerDesc");
        let under = |name: &'static str| {
            cad.all(name)
                .chain(old.into_iter().flat_map(move |o| o.all(name)))
        };
        let mut nodes: Vec<Node<'d>> = Vec::new();
        let mut by_name = BTreeMap::new();
        for node in under("Layer") {
            let Some(name) = node.attr("name") else {
                notes.invalid(file, "Layer", "a layer without a name is not read");
                continue;
            };
            if nodes.len() >= LAYERS_MAX {
                notes.invalid(
                    file,
                    "Layer",
                    format!("more than {LAYERS_MAX} layers; the rest is not read"),
                );
                break;
            }
            if by_name.contains_key(name) {
                notes.invalid(file, name, "a second layer of this name is not read");
                continue;
            }
            by_name.insert(name, nodes.len());
            nodes.push(node);
        }
        let stackups: Vec<Node<'d>> = under("Stackup").collect();
        if stackups.len() > 1 {
            let text = "a board with several stackups: only the first is read";
            notes.ignored(file, "Stackup", text);
        }
        let mut lines = stackups.first().map_or_else(Vec::new, |s| lines(*s));
        if is_upside_down(&lines, &nodes, &by_name) {
            lines.reverse();
        }
        let depths = depths(&lines, &nodes, &by_name);
        let all: Vec<FileLayer<'d>> = nodes
            .iter()
            .enumerate()
            .map(|(i, node)| file_layer(*node, depths.get(&i).copied()))
            .collect();
        for l in &all {
            let is_sided = !matches!(
                l.layer.kind(),
                LayerKind::Copper | LayerKind::Outline | LayerKind::Other
            );
            if kind(&function(l.node)) != LayerKind::Other
                && !is_sided
                && l.layer.role == LayerRole::Other
            {
                let text = "a layer of this function needs a side; it is read as a drawing";
                notes.invalid(file, &l.layer.name, text);
            }
        }
        let specs = header.map(specs).unwrap_or_default();
        let mut out = Layers {
            all,
            by_name,
            stackup: Vec::new(),
            thickness: None,
        };
        out.stackup = lines
            .iter()
            .filter_map(|l| out.stackup_line(*l, &specs, unit))
            .collect();
        out.thickness = thickness(stackups.first().copied(), &out.stackup, unit);
        out
    }

    /// The layer of this name, by index
    pub fn find(&self, name: &str) -> Option<usize> {
        self.by_name.get(name).copied()
    }

    /// Whether the stackup says how thick the sheets between the copper are
    pub fn has_sheets(&self) -> bool {
        let mut sheets = self.stackup.iter();
        sheets.any(|l| l.role == StackupRole::Dielectric && l.thickness.is_some())
    }

    /// The copper layers, from the top of the board down
    pub fn copper(&self) -> Vec<usize> {
        let mut out: Vec<usize> = (0..self.all.len())
            .filter(|i| self.all[*i].layer.is_copper())
            .collect();
        out.sort_by_key(|i| self.all[*i].layer.role);
        out
    }

    /// The copper layers that a `Span` joins, the upper one first; `None` for one that names no copper, or for all
    pub fn span(&self, node: Option<Node<'d>>) -> Option<[Depth; 2]> {
        let span = node?;
        let depth = |name: &str| {
            let layer = self.find(span.attr(name)?)?;
            self.all[layer].layer.role.depth()
        };
        let (from, to) = (depth("fromLayer")?, depth("toLayer")?);
        Some([from.min(to), from.max(to)])
    }

    /// Whether a layer is for holes
    pub fn is_drilled(&self, layer: usize) -> bool {
        matches!(function(self.all[layer].node).as_str(), "DRILL" | "ROUT")
    }

    /// The layers of this role
    pub fn of(&self, role: LayerRole) -> impl Iterator<Item = usize> {
        (0..self.all.len()).filter(move |i| self.all[*i].layer.role == role)
    }

    /// The layer table of the layout
    pub fn table(&self) -> Vec<LayerDef> {
        let def = |(i, l): (usize, &FileLayer<'d>)| LayerDef {
            ordinal: i as i32,
            layer: l.layer.clone(),
            kind: match function(l.node).as_str() {
                "PLANE" => "power",
                "MIXED" => "mixed",
                f if is_copper(f) => "signal",
                _ => "user",
            }
            .to_owned(),
            user_name: None,
        };
        self.all.iter().enumerate().map(def).collect()
    }

    /// A line of the stackup; `None` for what is no layer of the board or has nothing stated on it
    fn stackup_line(
        &self,
        line: Node<'d>,
        specs: &BTreeMap<&'d str, Node<'d>>,
        unit: f64,
    ) -> Option<StackupLayer> {
        let name = line.attr("layerOrGroupRef")?;
        let known = self.find(name).map(|i| &self.all[i]);
        let what = known.map(|l| function(l.node)).unwrap_or_default();
        // The first revision names no dielectric in its layers; the material tells air from it
        let stated = line.attr("materialType");
        let is_sheet = what.starts_with("DIEL")
            || (known.is_none() && stated.is_some_and(|m| !m.eq_ignore_ascii_case("AIR")));
        let role = match known.map(|l| l.layer.role) {
            _ if is_sheet => StackupRole::Dielectric,
            Some(LayerRole::Other) | None => return None,
            Some(role) => StackupRole::Layer(role),
        };
        let thickness = length(line, "thickness", unit)
            .map(|t| t.round() as i64)
            .filter(|t| *t > 0);
        let is_told = match role {
            StackupRole::Dielectric => true,
            StackupRole::Layer(role) => {
                matches!(role.kind(), LayerKind::Copper | LayerKind::Mask) || thickness.is_some()
            }
        };
        if !is_told {
            return None;
        }
        let named = line
            .all("SpecRef")
            .filter_map(|s| specs.get(s.attr("id")?).copied());
        let named: Vec<Node<'d>> = named.collect();
        let property = |element: &str, of: &str, value: &'static str| {
            let typed = named.iter().flat_map(|s| s.all(element));
            typed
                .filter(|e| e.attr("type") == Some(of))
                .find_map(|e| e.all("Property").find(|p| p.attr(value).is_some()))
        };
        let material = property("General", "MATERIAL", "text").and_then(|p| p.attr("text"));
        let epsilon_r = property("Dielectric", "DIELECTRIC_CONSTANT", "value")
            .and_then(|p| number(p, "value"))
            .filter(|e| *e >= 1.0 && role == StackupRole::Dielectric);
        let kind = match (role, what.as_str()) {
            (StackupRole::Dielectric, "DIELCORE") => "core".to_owned(),
            (StackupRole::Dielectric, "DIELPREG") => "prepreg".to_owned(),
            (StackupRole::Layer(LayerRole::Copper(_)), _) => "copper".to_owned(),
            (_, "") => "dielectric".to_owned(),
            (_, other) => other.to_ascii_lowercase(),
        };
        Some(StackupLayer {
            name: name.to_owned(),
            kind,
            role,
            thickness,
            material: material.or(stated).map(str::to_owned),
            epsilon_r,
        })
    }
}

fn file_layer(node: Node<'_>, depth: Option<Depth>) -> FileLayer<'_> {
    let function = function(node);
    let kind = kind(&function);
    let role = match (depth, kind, side(node)) {
        (Some(depth), ..) => LayerRole::Copper(depth),
        (None, LayerKind::Outline, _) => LayerRole::Outline,
        (None, _, Some(side)) => LayerRole::on(kind, side),
        (None, _, None) => LayerRole::Other,
    };
    FileLayer {
        node,
        layer: Layer::new(node.attr("name").unwrap_or_default(), role),
        side: side(node),
        is_negative: node
            .attr("polarity")
            .is_some_and(|p| p.eq_ignore_ascii_case("NEGATIVE")),
        treatment: treatment(node, &function),
    }
}

/// The lines of a stackup from first to last, groups that it names put in their place
fn lines<'d>(stackup: Node<'d>) -> Vec<Node<'d>> {
    let groups: Vec<Node<'d>> = stackup.all("StackupGroup").collect();
    let name = |g: Node<'d>| g.attr("name").or_else(|| g.attr("stackupGroupName"));
    let by_name: BTreeMap<&'d str, Node<'d>> = groups
        .iter()
        .filter_map(|g| Some((name(*g)?, *g)))
        .collect();
    let inner: BTreeSet<&'d str> = groups
        .iter()
        .flat_map(|g| g.all("StackupLayer"))
        .filter_map(|l| l.attr("layerOrGroupRef"))
        .filter(|n| by_name.contains_key(n))
        .collect();
    let mut out = Vec::new();
    for group in &groups {
        if name(*group).is_none_or(|n| !inner.contains(n)) {
            group_lines(*group, &by_name, 0, &mut out);
        }
    }
    out
}

fn group_lines<'d>(
    group: Node<'d>,
    groups: &BTreeMap<&'d str, Node<'d>>,
    depth: usize,
    out: &mut Vec<Node<'d>>,
) {
    let mut own: Vec<Node<'d>> = group.all("StackupLayer").collect();
    let sequence = |l: &Node<'d>| l.attr("sequence").and_then(|s| s.parse::<u32>().ok());
    if own.iter().all(|l| sequence(l).is_some()) {
        own.sort_by_key(sequence);
    }
    for line in own {
        if out.len() >= LAYERS_MAX {
            return;
        }
        match line.attr("layerOrGroupRef").and_then(|n| groups.get(n)) {
            Some(inner) if depth < GROUP_DEPTH_MAX => group_lines(*inner, groups, depth + 1, out),
            Some(_) => {}
            None => out.push(line),
        }
    }
}

/// The copper layers of the stackup, by index, in its order
fn stacked(lines: &[Node<'_>], nodes: &[Node<'_>], by_name: &BTreeMap<&str, usize>) -> Vec<usize> {
    let mut out = Vec::new();
    for line in lines {
        let layer = line.attr("layerOrGroupRef").and_then(|n| by_name.get(n));
        if let Some(i) = layer.filter(|i| is_copper(&function(nodes[**i])))
            && !out.contains(i)
        {
            out.push(*i);
        }
    }
    out
}

/// Whether the stackup begins at the bottom of the board
fn is_upside_down(lines: &[Node<'_>], nodes: &[Node<'_>], by_name: &BTreeMap<&str, usize>) -> bool {
    let copper = stacked(lines, nodes, by_name);
    let side_of = |i: Option<&usize>| i.and_then(|i| side(nodes[*i]));
    copper.len() > 1
        && side_of(copper.first()) != Some(Side::Front)
        && side_of(copper.last()) != Some(Side::Back)
        && (side_of(copper.first()) == Some(Side::Back)
            || side_of(copper.last()) == Some(Side::Front))
}

/// How deep each copper layer lies: in the order of the stackup, and a layer that it lacks after the one before it in
/// the list of layers. Without a stackup the list gives the order, with the outer layers at its ends.
fn depths(
    lines: &[Node<'_>],
    nodes: &[Node<'_>],
    by_name: &BTreeMap<&str, usize>,
) -> BTreeMap<usize, Depth> {
    let mut order = stacked(lines, nodes, by_name);
    let listed: Vec<usize> = (0..nodes.len())
        .filter(|i| is_copper(&function(nodes[*i])))
        .collect();
    if order.is_empty() {
        order = listed.clone();
        order.sort_by_key(|i| match side(nodes[*i]) {
            Some(Side::Front) => 0,
            None => 1,
            Some(Side::Back) => 2,
        });
    }
    for (place, layer) in listed.iter().enumerate() {
        if order.contains(layer) {
            continue;
        }
        let before = listed[..place].last();
        let at = before.and_then(|b| order.iter().position(|o| o == b));
        order.insert(at.map_or(0, |at| at + 1), *layer);
    }
    if let [only] = order.as_slice()
        && side(nodes[*only]) == Some(Side::Back)
    {
        return BTreeMap::from([(*only, Depth::BOTTOM)]);
    }
    let count = order.len();
    let deep = |(place, layer): (usize, &usize)| Some((*layer, Depth::nth(place, count)?));
    order.iter().enumerate().filter_map(deep).collect()
}

/// The specifications of the file by name
fn specs<'d>(header: Node<'d>) -> BTreeMap<&'d str, Node<'d>> {
    header
        .all("Spec")
        .filter_map(|s| Some((s.attr("name")?, s)))
        .collect()
}

/// How thick the board is: as the stackup states it, else its layers together when each has a thickness
fn thickness(stackup: Option<Node<'_>>, layers: &[StackupLayer], unit: f64) -> Option<i64> {
    let stated = length(stackup?, "overallThickness", unit)
        .map(|t| t.round() as i64)
        .filter(|t| *t > 0);
    stated.or_else(|| {
        let sum: Option<i64> = layers.iter().map(|l| l.thickness).sum();
        sum.filter(|t| *t > 0)
    })
}

#[cfg(test)]
mod tests {
    use super::super::xml::Document;
    use super::*;

    /// The layers of this `CadData`, as their roles are dumped, and the stackup
    fn read(cad: &str, header: &str) -> (Vec<String>, Vec<StackupLayer>, Option<i64>) {
        let text = format!("<e><CadHeader>{header}</CadHeader><CadData>{cad}</CadData></e>");
        let doc = Document::parse(&text).unwrap();
        let (cad, header) = (doc.root().child("CadData"), doc.root().child("CadHeader"));
        let layers = Layers::read(cad.unwrap(), header, 1e6, "f", &mut Notes::default());
        let roles = layers
            .all
            .iter()
            .map(|l| format!("{} {}", l.layer, l.layer.role.dumped()));
        (roles.collect(), layers.stackup, layers.thickness)
    }

    fn layer(name: &str, function: &str, side: &str) -> String {
        format!(
            r#"<Layer name="{name}" layerFunction="{function}" side="{side}" polarity="POSITIVE"/>"#
        )
    }

    fn stack(lines: &[(&str, f64)]) -> String {
        let line = |(name, thick): &(&str, f64)| {
            format!(r#"<StackupLayer layerOrGroupRef="{name}" thickness="{thick}"/>"#)
        };
        let lines: String = lines.iter().map(line).collect();
        format!("<Stackup><StackupGroup>{lines}</StackupGroup></Stackup>")
    }

    /// The order of the copper is that of the stackup, whatever the list of layers says
    #[test]
    fn roles_by_function_side_and_stackup() {
        let layers = [
            layer("BOT", "SIGNAL", "BOTTOM"),
            layer("TOP", "CONDUCTOR", "TOP"),
            layer("PWR", "PLANE", "INTERNAL"),
            layer("SIG", "MIXED", "INNER"),
            layer("D1", "DIELCORE", "INTERNAL"),
            layer("SMT", "SOLDERMASK", "TOP"),
            layer("PB", "PASTEMASK", "BOTTOM"),
            layer("LEG", "LEGEND", "BOTTOM"),
            layer("EDGE", "BOARD_OUTLINE", "ALL"),
            layer("NOTE", "DOCUMENT", "TOP"),
            layer("SM", "SOLDERMASK", "NONE"),
        ];
        let down = [
            ("TOP", 0.035),
            ("SIG", 0.0),
            ("D1", 1.0),
            ("PWR", 0.035),
            ("BOT", 0.035),
        ];
        let mut up = down;
        up.reverse();
        for order in [down, up] {
            let (roles, stackup, thickness) = read(&(layers.concat() + &stack(&order)), "");
            let wanted = [
                "BOT copper:back",
                "TOP copper:front",
                "PWR copper:2",
                "SIG copper:1",
                "D1 other",
                "SMT mask:front",
                "PB paste:back",
                "LEG silk:back",
                "EDGE outline",
                "NOTE other",
                "SM other",
            ];
            assert_eq!(roles, wanted);
            let names: Vec<&str> = stackup.iter().map(|l| l.name.as_str()).collect();
            assert_eq!(names, ["TOP", "SIG", "D1", "PWR", "BOT"]);
            assert_eq!(
                (stackup[1].thickness, stackup[2].thickness),
                (None, Some(1_000_000))
            );
            assert_eq!(thickness, None, "one layer has no thickness");
        }
    }

    /// The first revision nests its layers and names the material in the stackup
    #[test]
    fn layers_of_the_first_revision() {
        let layers = layer("A", "SIGNAL", "TOP") + &layer("B", "SIGNAL", "BOTTOM");
        let stackup = r#"<Stackup><StackupGroup>
            <StackupLayer layerOrGroupRef="S" materialType="AIR" thickness="0"/>
            <StackupLayer layerOrGroupRef="A" materialType="COPPER" thickness="0.04"/>
            <StackupLayer layerOrGroupRef="X" materialType="FR-4" thickness="1.5"/>
            <StackupLayer layerOrGroupRef="B" materialType="COPPER" thickness="0.04"/></StackupGroup></Stackup>"#;
        let (roles, stackup, thickness) =
            read(&format!("<LayerDesc>{layers}{stackup}</LayerDesc>"), "");
        assert_eq!(roles, ["A copper:front", "B copper:back"]);
        let roles: Vec<StackupRole> = stackup.iter().map(|l| l.role).collect();
        let copper = |side| StackupRole::Layer(LayerRole::on(LayerKind::Copper, side));
        assert_eq!(
            roles,
            [
                copper(Side::Front),
                StackupRole::Dielectric,
                copper(Side::Back)
            ]
        );
        assert_eq!(stackup[1].material.as_deref(), Some("FR-4"));
        assert_eq!(thickness, Some(1_580_000));
    }

    #[test]
    fn material_from_the_specifications_and_groups_in_groups() {
        let layers = layer("A", "SIGNAL", "TOP")
            + &layer("D", "DIELPREG", "INTERNAL")
            + &layer("B", "SIGNAL", "BOTTOM");
        let stackup = r#"<Stackup overallThickness="0.3"><StackupGroup name="ALL">
            <StackupLayer layerOrGroupRef="B" sequence="3"/><StackupLayer layerOrGroupRef="G" sequence="2"/>
            <StackupLayer layerOrGroupRef="A" sequence="1"/></StackupGroup>
            <StackupGroup name="G"><StackupLayer layerOrGroupRef="D" thickness="0.2"><SpecRef id="P"/></StackupLayer></StackupGroup></Stackup>"#;
        let specs = r#"<Spec name="P"><General type="MATERIAL"><Property text="1080"/></General>
            <Dielectric type="DIELECTRIC_CONSTANT"><Property value="4.1"/></Dielectric></Spec>"#;
        let (_, stackup, thickness) = read(&(layers + stackup), specs);
        let names: Vec<&str> = stackup.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(names, ["A", "D", "B"]);
        assert_eq!(
            (stackup[1].material.as_deref(), stackup[1].epsilon_r),
            (Some("1080"), Some(4.1))
        );
        assert_eq!(
            (stackup[1].kind.as_str(), thickness),
            ("prepreg", Some(300_000))
        );
    }

    /// Without a stackup the sides give the outer layers; a single layer on the back stays there
    #[test]
    fn copper_without_a_stackup() {
        let layers = layer("B", "SIGNAL", "BOTTOM")
            + &layer("I", "SIGNAL", "INTERNAL")
            + &layer("A", "SIGNAL", "TOP");
        assert_eq!(
            read(&layers, "").0,
            ["B copper:back", "I copper:1", "A copper:front"]
        );
        let one = layer("B", "SIGNAL", "BOTTOM");
        assert_eq!(read(&one, "").0, ["B copper:back"]);
    }
}
