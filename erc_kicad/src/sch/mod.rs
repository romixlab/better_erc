//! The KiCad schematic hierarchy into a [`Board`]: the root sheet and its sub-sheets as sheet instances (a file
//! used twice is two instances, each with its own references), parts with their units, fields, flags and
//! KiCad 10 variants, pin instances, nets built by `connect` with KiCad's rules, labels, power symbols, sheet
//! pins and no-connect flags.

pub(crate) mod connect;
pub(crate) mod font;
pub(crate) mod geom;
mod names;
pub(crate) mod outline;
pub(crate) mod parse;

use crate::notes::Notes;
use crate::sexpr::{self, Sexp};
use crate::wks;
use connect::{Item, NameKind};
use erc_model::drawing_sheet::SheetTemplate;
use erc_model::geometry::stacked_numbers;
use erc_model::*;
use parse::{PinMapOverride, SchFile, SchLabelKind, SchSheet, VariantOverride};
use std::collections::HashMap;
use std::sync::Arc;

/// A sheet instance: one use of a sheet file in the hierarchy
#[derive(Debug, Clone)]
pub(crate) struct Inst {
    /// Index into the files read
    pub file: usize,
    pub parent: Option<usize>,
    /// The sheet symbol in the parent's file
    pub sheet_in_parent: Option<usize>,
    /// Symbol instance path: `/root-uuid/sheet-uuid/...`
    pub key: String,
    /// The netlist's sheet path of UUIDs: `/` for the root, `/sheet-uuid/...`
    pub uuid_path: String,
    /// Human path with a trailing slash: `/`, `/MCU/`
    pub path: String,
    pub name: String,
    /// The fields of its sheet symbol, which a field of a part in it may name (`${RS}`)
    pub fields: Vec<(String, String)>,
    /// The `Reference Suffix` fields of the sheets down to this one, joined
    pub ref_suffix: String,
    pub page: Option<String>,
    pub depth: usize,
    pub on_board: bool,
    pub in_bom: bool,
    pub dnp: bool,
}

/// A placed symbol resolved for one sheet instance
#[derive(Debug, Clone, Default)]
pub(crate) struct SymRes {
    pub reference: String,
    pub unit: u32,
    pub on_board: Option<bool>,
    pub variants: Vec<VariantOverride>,
}

/// A net name as KiCad escapes it: `/` becomes `{slash}`, line breaks are dropped
pub(crate) fn escape_netname(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '/' => out.push_str("{slash}"),
            '\n' | '\r' => {}
            c => out.push(c),
        }
    }
    out
}

/// What a sheet adds to the designators of the parts in it (KiCad after version 10)
fn ref_suffix(sheet: &SchSheet) -> &str {
    let mut fields = sheet.fields.iter();
    fields
        .find(|(name, _)| name == "Reference Suffix")
        .map_or("", |(_, text)| text)
}

/// A part's field with each `${NAME}` that names a field of its sheet symbol replaced by that field's text. A name
/// the part has a field of itself is the part's own, and stays as written, like any other variable.
pub(crate) fn with_sheet_fields<'a>(
    text: &str,
    sheet: &[(String, String)],
    own: impl Iterator<Item = &'a str> + Clone,
) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("${") {
        let Some(len) = rest[start..].find('}') else {
            break;
        };
        let name = &rest[start + 2..start + len];
        let field = sheet
            .iter()
            .find(|(k, _)| k == name && !own.clone().any(|o| o == name));
        let end = start + len + 1;
        match field {
            Some((_, value)) => {
                out.push_str(&rest[..start]);
                out.push_str(value);
            }
            None => out.push_str(&rest[..end]),
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

/// KiCad's escaped text (`{slash}`, `{comma}`, ...) back to plain text; formatting braces (`~{RST}`) stay
pub(crate) fn unescape(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c != '{' {
            out.push(c);
            i += 1;
            continue;
        }
        let prev = if i > 0 { Some(chars[i - 1]) } else { None };
        let mut depth = 1;
        let mut token = String::new();
        let mut j = i + 1;
        let mut terminated = false;
        while j < chars.len() {
            match chars[j] {
                '{' => depth += 1,
                '}' => depth -= 1,
                _ => {}
            }
            if depth == 0 {
                terminated = true;
                break;
            }
            token.push(chars[j]);
            j += 1;
        }
        if !terminated {
            out.push('{');
            out += &unescape(&token);
            break;
        }
        let plain = match token.as_str() {
            _ if matches!(prev, Some('$' | '~' | '^' | '_')) => None,
            "dblquote" => Some("\""),
            "quote" => Some("'"),
            "lt" => Some("<"),
            "gt" => Some(">"),
            "backslash" => Some("\\"),
            "slash" => Some("/"),
            "bar" => Some("|"),
            "comma" => Some(","),
            "colon" => Some(":"),
            "space" => Some(" "),
            "dollar" => Some("$"),
            "tab" => Some("\t"),
            "return" => Some("\n"),
            "brace" => Some("{"),
            _ => None,
        };
        match plain {
            Some(p) => out += p,
            None => {
                out.push('{');
                out += &unescape(&token);
                out.push('}');
            }
        }
        i = j + 1;
    }
    out
}

/// A label's text as KiCad names its net: unescaped, then `/` escaped again
pub(crate) fn label_netname(text: &str) -> String {
    escape_netname(&unescape(text))
}

/// A stable 64-bit FNV-1a hash of an s-expression, as hex
pub(crate) fn hash(s: &Sexp) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    let mut feed = |b: &[u8]| {
        for &x in b {
            h ^= x as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
    };
    let mut stack = vec![s];
    while let Some(x) = stack.pop() {
        match x {
            Sexp::List(items) => {
                feed(b"(");
                stack.extend(items.iter().rev());
            }
            Sexp::Atom(a) => {
                feed(a.as_bytes());
                feed(b" ");
            }
            Sexp::Str(t) => {
                feed(b"\"");
                feed(t.as_bytes());
                feed(b"\" ");
            }
        }
    }
    format!("{h:016x}")
}

/// `rel` from the directory of `base`, both `/` separated: `a/b/../c.kicad_sch` is `a/c.kicad_sch`. A path that leaves
/// the project directory keeps the `..` it starts with, an absolute one its `/`.
pub(crate) fn join(base: &str, rel: &str) -> String {
    let rel = rel.replace('\\', "/");
    let path = match base.rfind('/') {
        Some(i) if !rel.starts_with('/') => format!("{}/{rel}", &base[..i]),
        _ => rel,
    };
    let root = if path.starts_with('/') { "/" } else { "" };
    let mut parts: Vec<&str> = Vec::new();
    for p in path.split('/') {
        match p {
            "" | "." => {}
            ".." if parts.last().is_some_and(|last| *last != "..") => {
                parts.pop();
            }
            // Nothing is above the root
            ".." if !root.is_empty() => {}
            p => parts.push(p),
        }
    }
    format!("{root}{}", parts.join("/"))
}

/// The KiCad major version that writes a schematic format version
pub fn kicad_of_format(format: u32) -> u32 {
    if format <= 20231120 {
        8
    } else if format <= 20250114 {
        9
    } else {
        10
    }
}

/// Reads each sheet file once
struct Loader<'a> {
    files: &'a dyn Files,
    sch: Vec<SchFile>,
    geom: Vec<geom::RawSheet>,
    names: Vec<String>,
    /// The text of each file: a sheet can name a file in more than one way (`../board/main.kicad_sch`)
    texts: Vec<String>,
    index: HashMap<String, usize>,
    notes: Vec<ImportNote>,
    fonts: outline::Fonts,
}

impl Loader<'_> {
    fn load(&mut self, path: &str) -> Result<usize, ImportError> {
        if let Some(&i) = self.index.get(path) {
            return Ok(i);
        }
        let bytes = self
            .files
            .read(path)
            .ok_or_else(|| ImportError::Missing(path.to_string()))?;
        let text = String::from_utf8(bytes).map_err(|_| ImportError::Invalid {
            file: path.into(),
            message: "not UTF-8".into(),
        })?;
        let parsed = sexpr::parse(&text).map_err(|e| ImportError::Invalid {
            file: path.into(),
            message: e.to_string(),
        })?;
        let root = match parsed.as_slice() {
            [r] if r.head() == Some("kicad_sch") => r,
            _ => {
                return Err(ImportError::Invalid {
                    file: path.into(),
                    message: "not a KiCad schematic: no `(kicad_sch ...)`".into(),
                });
            }
        };
        let mut notes = Notes::new(path);
        let f = parse::read(root, &sexpr::Lines::of(&text), &mut notes);
        self.notes.extend(notes.into_vec());
        self.sch.push(f);
        self.geom
            .push(geom::read(&self.fonts, root, &sexpr::Lines::of(&text)));
        self.names.push(path.to_string());
        self.texts.push(text);
        self.index.insert(path.to_string(), self.sch.len() - 1);
        Ok(self.sch.len() - 1)
    }
}

/// What the project file says of its schematic
#[derive(Clone, Copy, Debug, Default)]
pub struct FromProject<'a> {
    /// KiCad 9 and 10 keep the bus aliases there; KiCad 8 in the sheets, which are read too
    pub bus_aliases: &'a [(String, Vec<String>)],
    /// Where the drawing sheet template is (`page_layout_descr_file`); empty for KiCad's own
    pub drawing_sheet: &'a str,
}

/// Reads the schematic hierarchy whose root sheet is `root` (a path among `files`)
pub fn read(
    files: &dyn Files,
    root: &str,
    opts: &ImportOptions,
    project: FromProject<'_>,
) -> Result<(Board, Vec<ImportNote>), ImportError> {
    let mut ld = Loader {
        files,
        sch: Vec::new(),
        geom: Vec::new(),
        names: Vec::new(),
        texts: Vec::new(),
        index: HashMap::new(),
        notes: Vec::new(),
        fonts: outline::Fonts::new(opts),
    };
    let mut notes = Notes::new(root);
    let root_file = ld.load(root)?;
    let mut insts = vec![Inst {
        file: root_file,
        parent: None,
        sheet_in_parent: None,
        key: String::new(),
        uuid_path: "/".into(),
        path: "/".into(),
        name: String::new(),
        fields: Vec::new(),
        ref_suffix: String::new(),
        page: None,
        depth: 0,
        on_board: true,
        in_bom: true,
        dnp: false,
    }];
    insts[0].key = format!("/{}", ld.sch[root_file].uuid);
    // Breadth first, so instances come in hierarchy order
    let mut next = 0;
    while next < insts.len() {
        let parent = insts[next].clone();
        let sheets = ld.sch[parent.file].sheets.clone();
        for (si, sh) in sheets.iter().enumerate() {
            let at = format!("sheet {} in {}", sh.name, ld.names[parent.file]);
            if sh.file.is_empty() {
                continue;
            }
            let path = join(&ld.names[parent.file], &sh.file);
            let above = || std::iter::successors(Some(next), |&i| insts[i].parent);
            // A sheet that contains itself, directly or further down, would never end
            if parent.depth >= 64 || above().any(|i| ld.names[insts[i].file] == path) {
                notes.invalid(&at, "the sheet contains itself; not read again");
                continue;
            }
            let file = match ld.load(&path) {
                Ok(f) => f,
                Err(e) => {
                    notes.missing(&at, &e.to_string());
                    continue;
                }
            };
            if above().any(|i| ld.texts[insts[i].file] == ld.texts[file]) {
                notes.invalid(&at, "the sheet contains itself; not read again");
                continue;
            }
            let page = sh
                .instances
                .iter()
                .find(|(p, _)| *p == parent.key)
                .and_then(|(_, page)| page.clone());
            let uuid_path = if parent.uuid_path == "/" {
                format!("/{}", sh.uuid)
            } else {
                format!("{}/{}", parent.uuid_path, sh.uuid)
            };
            insts.push(Inst {
                file,
                parent: Some(next),
                sheet_in_parent: Some(si),
                key: format!("{}/{}", parent.key, sh.uuid),
                uuid_path,
                path: format!("{}{}/", parent.path, escape_netname(&sh.name)),
                name: sh.name.clone(),
                fields: sh.fields.clone(),
                ref_suffix: format!("{}{}", parent.ref_suffix, ref_suffix(sh)),
                page,
                depth: parent.depth + 1,
                on_board: parent.on_board && sh.on_board.unwrap_or(true),
                in_bom: parent.in_bom && sh.in_bom.unwrap_or(true),
                dnp: parent.dnp || sh.dnp.unwrap_or(false),
            });
        }
        next += 1;
    }

    // Each placed symbol's reference and unit in each instance
    let project_name = root
        .rsplit('/')
        .next()
        .unwrap_or(root)
        .trim_end_matches(".kicad_sch")
        .to_string();
    let Loader {
        sch,
        mut geom,
        names,
        notes: mut all_notes,
        fonts,
        ..
    } = ld;
    let mut syms: Vec<Vec<SymRes>> = Vec::new();
    for inst in &insts {
        let f = &sch[inst.file];
        let mut list = Vec::new();
        for s in &f.symbols {
            let found = s
                .instances
                .iter()
                .filter(|i| i.path == inst.key)
                .max_by_key(|i| i.project == project_name);
            let res = match found {
                Some(i) => SymRes {
                    reference: i.reference.clone(),
                    unit: i.unit.unwrap_or(s.unit),
                    on_board: s.on_board,
                    variants: i.variants.clone(),
                },
                None => {
                    let reference = s.property("Reference").unwrap_or("?").to_string();
                    if !reference.starts_with('#') {
                        notes.missing(
                            &format!("symbol {reference} in {}", names[inst.file]),
                            &format!(
                                "no instance for sheet path {}; the Reference field is used",
                                inst.key
                            ),
                        );
                    }
                    SymRes {
                        reference,
                        unit: s.unit,
                        on_board: s.on_board,
                        variants: Vec::new(),
                    }
                }
            };
            list.push(res);
        }
        syms.push(list);
    }

    let kicad = opts.kicad_version.unwrap_or_else(|| {
        sch.iter()
            .filter_map(|f| f.version.as_deref()?.parse::<u32>().ok())
            .max()
            .map_or(10, kicad_of_format)
    });
    let mut aliases: HashMap<String, Vec<String>> = HashMap::new();
    for (name, members) in sch
        .iter()
        .flat_map(|f| &f.bus_aliases)
        .chain(project.bus_aliases)
    {
        aliases.insert(name.clone(), members.clone());
    }
    let conn = connect::build(&connect::Input {
        files: &sch,
        insts: &insts,
        syms: &syms,
        kicad,
        aliases: &aliases,
    });
    let mut board = assemble(
        &sch,
        &names,
        &insts,
        &syms,
        &conn,
        &project_name,
        &mut notes,
    );
    let embedded = std::mem::take(&mut geom[root_file].embedded);
    let template = SheetTemplate {
        default_font: opts.default_font.clone(),
        ..wks::find(
            files,
            root,
            project.drawing_sheet,
            &embedded,
            &opts.path_vars,
        )
    };
    if let Some(problem) = &template.problem {
        notes.invalid("drawing sheet", problem);
    }
    let template = Arc::new(template);
    let mut drawn = geometry(&fonts, geom, &names, &insts, &syms);
    let mut sorted: Vec<(String, Vec<String>)> = aliases.into_iter().collect();
    sorted.sort_unstable();
    for sheet in &mut drawn.sheets {
        sheet.bus_aliases.clone_from(&sorted);
        sheet.template = Some(Arc::clone(&template));
    }
    map_drawn_pins(&board, &mut drawn);
    board.geometry = Some(drawn);
    for family in fonts.missing() {
        notes.missing(
            &format!("font {family}"),
            "no such font family on this system: its texts are measured in KiCad's stroke font",
        );
    }
    all_notes.extend(notes.into_vec());
    Ok((board, all_notes))
}

/// The drawing of each sheet file, by the first sheet instance of the file
fn geometry(
    fonts: &outline::Fonts,
    raw: Vec<geom::RawSheet>,
    names: &[String],
    insts: &[Inst],
    syms: &[Vec<SymRes>],
) -> Geometry {
    let mut sheets = Vec::new();
    for (i, r) in raw.into_iter().enumerate() {
        if let Some(first) = insts.iter().position(|inst| inst.file == i) {
            sheets.push(geom::place(
                fonts,
                r,
                &syms[first],
                &insts[first].fields,
                &names[i],
            ));
        }
    }
    Geometry { sheets }
}

/// Library symbol `l` in the model's terms under `name`, with the pins and unit names it has or takes from its parent
pub(crate) fn symbol_def(
    name: &str,
    l: &parse::LibSymbol,
    pins: &[parse::LibPin],
    unit_names: Vec<(u32, String)>,
) -> SymbolDef {
    SymbolDef {
        name: name.to_owned(),
        description: l.description.clone(),
        keywords: l.keywords.clone(),
        footprint_filters: l.footprint_filters.clone(),
        power: l.power,
        units: l.units,
        unit_names,
        pins: pins
            .iter()
            .map(|p| PinDef {
                number: p.number.clone(),
                name: p.name.clone(),
                unit: p.unit,
                body_style: p.body_style,
                etype: p.etype,
                style: p.style.clone(),
                hidden: p.hidden,
                alternates: p.alternates.clone(),
            })
            .collect(),
        fields: l.fields.clone(),
        duplicate_pins_are_jumpers: l.duplicate_pins_are_jumpers,
        jumper_pin_groups: l.jumper_pin_groups.clone(),
        hash: Some(l.hash.clone()),
        pin_maps: l.pin_maps.clone(),
        footprint_maps: l.footprint_maps.clone(),
    }
}

/// Gives the drawn pins of symbols with a pin map the pads they go to
fn map_drawn_pins(b: &Board, drawn: &mut Geometry) {
    for part in &b.parts {
        let Some(def) = part.symbol.map(|s| &b.symbols[s.index()]) else {
            continue;
        };
        let footprint = part.field("Footprint").unwrap_or("");
        for unit in &part.units {
            if !def.is_mapped(footprint, &unit.pin_map) {
                continue;
            }
            let symbols = drawn.sheets.iter_mut().flat_map(|s| &mut s.symbols);
            for symbol in symbols.filter(|s| s.uuid == unit.uuid) {
                for pin in &mut symbol.pins {
                    pin.pads = def.pads_of(footprint, &unit.pin_map, &pin.number);
                }
            }
        }
    }
}

/// The pin map each part's unit 1 asks for, and its variants by name, by designator. A unit 1 that asks for what
/// unit 1 asks for says nothing.
#[derive(Default)]
struct FirstUnits<'a> {
    base: HashMap<&'a str, &'a PinMapOverride>,
    variants: HashMap<(&'a str, &'a str), &'a PinMapOverride>,
}

impl<'a> FirstUnits<'a> {
    fn read(sch: &'a [SchFile], insts: &[Inst], syms: &'a [Vec<SymRes>]) -> FirstUnits<'a> {
        let mut out = FirstUnits::default();
        for (inst, resolved) in insts.iter().zip(syms) {
            let placed = sch[inst.file].symbols.iter().zip(resolved);
            for (s, res) in placed.filter(|(_, res)| res.unit == 1) {
                out.base.entry(&res.reference).or_insert(&s.pin_map);
                for v in &res.variants {
                    let key = (res.reference.as_str(), v.name.as_str());
                    out.variants.entry(key).or_insert(&v.pin_map);
                }
            }
        }
        out
    }

    /// What `asked` comes to on the part `reference`, in a variant or in the base design
    fn choice(
        &self,
        asked: &PinMapOverride,
        reference: &str,
        variant: Option<&str>,
    ) -> PinMapChoice {
        let first = || match variant {
            Some(v) => self.variants.get(&(reference, v)),
            None => self.base.get(reference),
        };
        match asked {
            PinMapOverride::Own(choice) => choice.clone(),
            PinMapOverride::FirstUnit => match first() {
                Some(PinMapOverride::Own(choice)) => choice.clone(),
                _ => PinMapChoice::default(),
            },
        }
    }
}

/// The board from the files, instances and connectivity
fn assemble(
    sch: &[SchFile],
    names: &[String],
    insts: &[Inst],
    syms: &[Vec<SymRes>],
    conn: &connect::Connectivity,
    project: &str,
    notes: &mut Notes,
) -> Board {
    let root = &sch[insts[0].file];
    let mut b = Board {
        name: project.to_string(),
        source: SourceInfo {
            tool: "kicad".into(),
            version: root.generator_version.clone().or(root.version.clone()),
            files: names.to_vec(),
            connectivity: None,
        },
        ..Board::default()
    };
    for inst in insts {
        b.sheets.push(Sheet {
            name: inst.name.clone(),
            file: names[inst.file].clone(),
            parent: inst.parent.map(SheetId::from_index),
            uuid_path: inst.uuid_path.clone(),
            page: inst.page.clone(),
            rev: sch[inst.file].rev.clone(),
            ref_suffix: inst.ref_suffix.clone(),
        });
    }
    // Library symbols, the first copy of each name
    let mut symbol_ids: HashMap<String, SymbolId> = HashMap::new();
    for f in sch {
        let mut keys: Vec<&String> = f.lib_symbols.keys().collect();
        keys.sort();
        for k in keys {
            if symbol_ids.contains_key(k) {
                continue;
            }
            let l = &f.lib_symbols[k];
            let mut pins = l.pins.clone();
            let mut unit_names = l.unit_names.clone();
            let parent = l.extends.as_ref().and_then(|e| {
                let lib = k.split_once(':').map_or("", |(lib, _)| lib);
                f.lib_symbols
                    .get(&format!("{lib}:{e}"))
                    .or_else(|| f.lib_symbols.get(e))
            });
            if pins.is_empty()
                && let Some(parent) = parent
            {
                pins = parent.pins.clone();
                if unit_names.is_empty() {
                    unit_names = parent.unit_names.clone();
                }
            }
            symbol_ids.insert(k.clone(), SymbolId::from_index(b.symbols.len()));
            let mut def = symbol_def(k, l, &pins, unit_names);
            if let Some(parent) = parent.filter(|_| l.pin_maps.is_empty()) {
                def.pin_maps.clone_from(&parent.pin_maps);
            }
            if let Some(parent) = parent.filter(|_| l.footprint_maps.is_empty()) {
                def.footprint_maps.clone_from(&parent.footprint_maps);
            }
            b.symbols.push(def);
        }
    }
    for (name, kind) in &conn.nets {
        b.nets.push(Net {
            name: name.clone(),
            kind: match kind {
                NameKind::Label => NetKind::Named,
                NameKind::Power => NetKind::Power,
                NameKind::Pin if name.starts_with("unconnected-(") => NetKind::Unconnected,
                NameKind::Pin => NetKind::Auto,
            },
            class: Facts::default(),
            pins: Vec::new(),
            labels: Vec::new(),
        });
    }

    let mut variants: HashMap<String, VariantId> = HashMap::new();
    let mut parts: HashMap<String, PartId> = HashMap::new();
    // (part, pin number) → the first of its pins, where a pin map is in use
    let mut mapped: HashMap<(PartId, String), PinId> = HashMap::new();
    let first_units = FirstUnits::read(sch, insts, syms);
    // (part, pad number, pin number where a pin map may give two pins one pad) → pin
    let mut pins: HashMap<(PartId, String, String), PinId> = HashMap::new();
    for (ii, inst) in insts.iter().enumerate() {
        let f = &sch[inst.file];
        let file = &names[inst.file];
        let src = Provenance::Schematic { file: file.clone() };
        let fact = |v: String| Fact::new(v, src.clone());
        let sheet = SheetId::from_index(ii);
        let nets = &conn.insts[ii];
        for (si, s) in f.symbols.iter().enumerate() {
            let res = &syms[ii][si];
            let lib = f.lib_symbols.get(s.lib_key());
            if lib.is_none() {
                notes.missing(
                    &format!("symbol {} in {file}", res.reference),
                    &format!("no library symbol `{}` in lib_symbols", s.lib_key()),
                );
            }
            let unit_pins = connect::unit_pins(f, si, res.unit);
            // A power symbol is not a part: its pin names a net
            if let Some(scope) = lib.and_then(|l| l.power) {
                let net = unit_pins
                    .first()
                    .and_then(|(p, _)| nets.item_net.get(&Item::Pin(si, *p)))
                    .map(|&n| NetId::from_index(n));
                let dangling = unit_pins
                    .first()
                    .is_some_and(|(p, _)| nets.alone.contains(&Item::Pin(si, *p)));
                b.labels.push(Label {
                    kind: match scope {
                        PowerScope::Global => LabelKind::Power,
                        PowerScope::Local => LabelKind::LocalPower,
                    },
                    text: s.property("Value").unwrap_or("").to_string(),
                    sheet,
                    at: Some(s.at),
                    shape: None,
                    child: None,
                    fields: Vec::new(),
                    net,
                    dangling,
                });
                continue;
            }
            let pin_map = first_units.choice(&s.pin_map, &res.reference, None);
            let placement = UnitPlacement {
                unit: res.unit,
                sheet,
                uuid: s.uuid.clone(),
                line: s.line,
                at: Some(Placement {
                    at: s.at,
                    rotation: s.rotation as f64,
                    mirror: s.mirror,
                }),
                pin_map: pin_map.clone(),
            };
            let unannotated = res.reference.ends_with('?');
            let existing = if unannotated {
                None
            } else {
                parts.get(&res.reference).copied()
            };
            let part = match existing {
                Some(p) => {
                    let part = &mut b.parts[p.index()];
                    if part.lib_id != s.lib_id {
                        notes.invalid(
                            &format!("symbol {} in {file}", res.reference),
                            &format!(
                                "reference also used by a `{}`; joined as one part",
                                part.lib_id
                            ),
                        );
                    }
                    part.units.push(placement);
                    p
                }
                None => {
                    let id = PartId::from_index(b.parts.len());
                    if !unannotated {
                        parts.insert(res.reference.clone(), id);
                    }
                    let own = s.properties.iter().map(|(k, _)| k.as_str());
                    let filled = |v: &str| with_sheet_fields(v, &inst.fields, own.clone());
                    let mut fields = Vec::new();
                    let mut blank_fields: Vec<String> = Vec::new();
                    for (k, v) in &s.properties {
                        if v.is_empty() && erc_model::user_field(k) && !blank_fields.contains(k) {
                            blank_fields.push(k.clone());
                        }
                        if k == "Reference" || v.is_empty() {
                            continue;
                        }
                        if !fields.iter().any(|f: &Field| f.name == *k) {
                            fields.push(Field::new(k.clone(), fact(filled(v))));
                        }
                    }
                    let value = filled(s.property("Value").unwrap_or(""));
                    let mut flags = PartFlags::default();
                    let flag =
                        |v: Option<bool>, inherited: Option<bool>, what: &str| -> Facts<bool> {
                            match (v, inherited) {
                                (_, Some(i)) => Facts::one(
                                    Fact::new(i, src.clone())
                                        .with_note(format!("{what} by its sheet")),
                                ),
                                (Some(v), None) => Facts::one(Fact::new(v, src.clone())),
                                (None, None) => Facts::default(),
                            }
                        };
                    flags.dnp = flag(s.dnp, inst.dnp.then_some(true), "DNP");
                    flags.in_bom = flag(
                        s.in_bom,
                        (!inst.in_bom).then_some(false),
                        "excluded from the BOM",
                    );
                    flags.on_board = flag(
                        s.on_board,
                        (!inst.on_board).then_some(false),
                        "excluded from the board",
                    );
                    flags.exclude_from_sim = flag(s.exclude_from_sim, None, "");
                    flags.in_pos_files = flag(s.in_pos_files, None, "");
                    let mut pvs = Vec::new();
                    for v in &res.variants {
                        let vid = *variants.entry(v.name.clone()).or_insert_with(|| {
                            b.variants.push(Variant {
                                name: v.name.clone(),
                                description: None,
                            });
                            VariantId::from_index(b.variants.len() - 1)
                        });
                        let mut pv = PartVariant {
                            variant: vid,
                            flags: PartFlags::default(),
                            fields: Vec::new(),
                            symbol: None,
                            pin_map: first_units.choice(&v.pin_map, &res.reference, Some(&v.name)),
                        };
                        // A variant that names the symbol's own library symbol changes nothing
                        if let Some(name) = v.symbol.as_ref().filter(|n| **n != s.lib_id) {
                            pv.symbol = symbol_ids.get(name).copied();
                            if pv.symbol.is_none() {
                                notes.missing(
                                    &format!("variant {} of {} in {file}", v.name, res.reference),
                                    &format!("no library symbol `{name}` in lib_symbols"),
                                );
                            }
                        }
                        for (k, on) in &v.flags {
                            let (slot, val) = match k.as_str() {
                                "exclude_from_bom" => (&mut pv.flags.in_bom, !on),
                                "exclude_from_board" => (&mut pv.flags.on_board, !on),
                                k => match pv.flags.by_name_mut(k) {
                                    Some(slot) => (slot, *on),
                                    None => continue,
                                },
                            };
                            slot.set(Fact::new(val, src.clone()));
                        }
                        for (k, val) in &v.fields {
                            pv.fields.push(Field::new(k.clone(), fact(filled(val))));
                        }
                        pvs.push(pv);
                    }
                    let footprint = field_value(&fields, "Footprint").unwrap_or("");
                    let def = symbol_ids.get(s.lib_key()).map(|d| &b.symbols[d.index()]);
                    let ties = def.map_or_else(Vec::new, |d| {
                        let groups = d.jumper_pin_groups.iter();
                        let pads = |pin: &String| d.pads_of(footprint, &pin_map, pin);
                        groups.map(|g| g.iter().flat_map(pads).collect()).collect()
                    });
                    b.parts.push(Part {
                        designator: res.reference.clone(),
                        blank_fields,
                        symbol: symbol_ids.get(s.lib_key()).copied(),
                        lib_id: s.lib_id.clone(),
                        sheet,
                        units: vec![placement],
                        fields,
                        value: Facts::one(
                            Fact::new(Value::parse(&value).0, src.clone())
                                .with_note("from the Value field"),
                        ),
                        flags,
                        variants: pvs,
                        pins: Vec::new(),
                        ties,
                    });
                    id
                }
            };
            let Some(lib) = lib else { continue };
            let def = symbol_ids.get(s.lib_key()).map(|d| &b.symbols[d.index()]);
            let footprint = b.parts[part.index()].field("Footprint").unwrap_or("");
            let is_mapped = def.is_some_and(|d| d.is_mapped(footprint, &pin_map));
            let numbers: Vec<Vec<String>> = unit_pins
                .iter()
                .map(|(pi, _)| match def {
                    Some(d) => d.pads_of(footprint, &pin_map, &lib.pins[*pi].number),
                    None => stacked_numbers(&lib.pins[*pi].number),
                })
                .collect();
            for ((pi, _), numbers) in unit_pins.iter().zip(numbers) {
                let lp = &lib.pins[*pi];
                let item = Item::Pin(si, *pi);
                let net = nets.item_net.get(&item).map(|&n| NetId::from_index(n));
                let alt = s.alternates.get(&lp.number).cloned();
                let etype = alt
                    .as_ref()
                    .and_then(|a| lp.alternates.iter().find(|x| x.name == *a))
                    .map_or(lp.etype, |a| a.etype);
                for number in numbers {
                    let drawn = if is_mapped {
                        lp.number.clone()
                    } else {
                        String::new()
                    };
                    let key = (part, number.clone(), drawn);
                    if let Some(&existing) = pins.get(&key) {
                        // A pin shared by units, or repeated: one pin, a named net wins over an auto one
                        let pin = &mut b.pins[existing.index()];
                        let auto = |n: Option<NetId>, b: &Board| {
                            n.is_none_or(|n| {
                                matches!(
                                    b.nets[n.index()].kind,
                                    NetKind::Auto | NetKind::Unconnected
                                )
                            })
                        };
                        if net.is_some() && auto(pin.net, &b) && !auto(net, &b) {
                            b.pins[existing.index()].net = net;
                        }
                        continue;
                    }
                    let id = PinId::from_index(b.pins.len());
                    if is_mapped {
                        mapped.entry((part, lp.number.clone())).or_insert(id);
                    }
                    pins.insert(key, id);
                    b.pins.push(PinInst {
                        part,
                        number,
                        name: lp.name.clone(),
                        unit: if lp.unit == 0 { res.unit } else { lp.unit },
                        etype: Facts::one(Fact::new(etype, src.clone())),
                        hidden: lp.hidden,
                        net,
                        no_connect: nets.no_connect.contains(&item),
                        alt: alt.clone(),
                        function: None,
                    });
                }
            }
        }
        for (li, l) in f.labels.iter().enumerate() {
            let item = Item::Label(li);
            let kind = match l.kind {
                SchLabelKind::Local => LabelKind::Local,
                SchLabelKind::Global => LabelKind::Global,
                SchLabelKind::Hierarchical => LabelKind::Hierarchical,
                SchLabelKind::Directive => LabelKind::Directive,
            };
            let net = nets.item_net.get(&item).map(|&n| NetId::from_index(n));
            let text = if l.kind == SchLabelKind::Directive && l.text.is_empty() {
                l.fields
                    .iter()
                    .map(|(k, v)| format!("{k}={v}"))
                    .collect::<Vec<_>>()
                    .join(" ")
            } else {
                l.text.clone()
            };
            b.labels.push(Label {
                kind,
                text,
                sheet,
                at: Some(l.at),
                shape: l.shape.clone(),
                child: None,
                fields: l.fields.clone(),
                net,
                dangling: nets.alone.contains(&item),
            });
        }
        for (shi, sh) in f.sheets.iter().enumerate() {
            let child = insts
                .iter()
                .position(|c| c.parent == Some(ii) && c.sheet_in_parent == Some(shi))
                .map(SheetId::from_index);
            for (pi, p) in sh.pins.iter().enumerate() {
                let item = Item::SheetPin(shi, pi);
                b.labels.push(Label {
                    kind: LabelKind::SheetPin,
                    text: p.name.clone(),
                    sheet,
                    at: Some(p.at),
                    shape: Some(p.shape.clone()),
                    child,
                    fields: Vec::new(),
                    net: nets.item_net.get(&item).map(|&n| NetId::from_index(n)),
                    dangling: nets.alone.contains(&item),
                });
            }
        }
        for (ni, at) in f.no_connects.iter().enumerate() {
            let pin = nets
                .nc_pins
                .get(&ni)
                .and_then(|list| match list.as_slice() {
                    [Item::Pin(si, pi)] => {
                        let res = &syms[ii][*si];
                        let part = parts.get(&res.reference)?;
                        let lib = f.lib_symbols.get(f.symbols[*si].lib_key())?;
                        let number = &lib.pins[*pi].number;
                        pins.get(&(*part, number.clone(), String::new()))
                            .or_else(|| mapped.get(&(*part, number.clone())))
                            .copied()
                    }
                    _ => None,
                });
            b.no_connects.push(NoConnect {
                sheet,
                at: *at,
                pin,
            });
        }
    }
    b.finish();
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sheet_field_fills_the_fields_of_its_parts() {
        let sheet = [
            ("RS".to_owned(), "470R".to_owned()),
            ("Mpn1".to_owned(), "SHEET".to_owned()),
        ];
        let own = ["Value", "Mpn1"];
        let filled = |t: &str| with_sheet_fields(t, &sheet, own.iter().copied());
        assert_eq!(filled("${RS}"), "470R");
        assert_eq!(filled("a ${RS} b ${RS}"), "a 470R b 470R");
        assert_eq!(filled("mx3:${Mpn1} ${REV}"), "mx3:${Mpn1} ${REV}");
        assert_eq!(filled("${RS"), "${RS");
    }

    #[test]
    fn paths_and_stacks() {
        assert_eq!(join("a/b.kicad_sch", "c.kicad_sch"), "a/c.kicad_sch");
        assert_eq!(join("b.kicad_sch", "sub/../c.kicad_sch"), "c.kicad_sch");
        assert_eq!(join("a/b.kicad_sch", "../c.kicad_sch"), "c.kicad_sch");
        assert_eq!(join("b.kicad_sch", "../s/c.kicad_sch"), "../s/c.kicad_sch");
        assert_eq!(join("../s/c.kicad_sch", "d.kicad_sch"), "../s/d.kicad_sch");
        assert_eq!(
            join("../s/c.kicad_sch", "../../d.kicad_sch"),
            "../../d.kicad_sch"
        );
        assert_eq!(join("a/b.kicad_sch", "/lib/../c.kicad_sch"), "/c.kicad_sch");
        assert_eq!(
            join("/lib/c.kicad_sch", "../../d.kicad_sch"),
            "/d.kicad_sch"
        );
        assert_eq!(stacked_numbers("[1,3-5]"), vec!["1", "3", "4", "5"]);
        assert_eq!(stacked_numbers("A1"), vec!["A1"]);
        assert_eq!(escape_netname("A/B\n"), "A{slash}B");
        assert_eq!(unescape("~{SYNC}{slash}~{RESET}"), "~{SYNC}/~{RESET}");
        assert_eq!(unescape("A{comma}B{x}"), "A,B{x}");
        assert_eq!(
            label_netname("~{SYNC}{slash}~{RESET}"),
            "~{SYNC}{slash}~{RESET}"
        );
    }
}
