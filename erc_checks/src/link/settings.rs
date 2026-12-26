//! The settings each board of a linked design is judged with (CFG-14).
//!
//! A linked board is judged with its own project file, whatever it is linked to. The host's file says more about it:
//! `[parts."sensor/U1"]`, `[connectors."sensor/J1"]`, `[nets."sensor/+3V3"]` and what it states about a net that a
//! link joins. Where both files state the same fact the host's holds. The boards joined into one are judged with the
//! host's file, and with what the linked boards' files state about their nets, parts and connectors under the names
//! these have there. [`Config::origins`] keeps which file a fact came from.

use super::LinkedDef;
use crate::board_facts::LinkedIntent;
use crate::ctx::{Config, Stated};
use crate::engine::RunOptions;
use crate::internals::PartSettings;
use crate::project_file::intent::ConnectorFacts;
use crate::project_file::nets::{NetFacts, NetVoltage, toml_key};
use erc_model::system::{SystemMap, designator, net_name, primary_name};
use erc_model::{Board, BoardId, Design, NetId, PartId, Subject};
use erc_parts::PartsLock;
use erc_parts::db::BoardParts;
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

/// The entry of the host's project file that a board of the design was linked by; `None` for the host's own boards
pub(crate) fn def_of<'c>(
    config: &'c Config,
    design: &Design,
    board: BoardId,
) -> Option<(&'c str, &'c LinkedDef)> {
    if board.index() == 0 {
        return None;
    }
    let name = &design.board(board).name;
    let entry = name.split_once('@').map_or(name.as_str(), |(name, _)| name);
    let (name, def) = config.linked.get_key_value(entry)?;
    def.board.is_some().then_some((name, def))
}

/// What a linked board is judged with by itself: its own project file, with lengths in the unit of the host's messages
pub(super) fn alone(host: &Config, def: &LinkedDef) -> Config {
    let mut config = def.project.config.clone();
    config.units = host.units;
    config
}

/// The settings of one board of the design before its nets join: the host's file for the host's boards; for a linked
/// board its own with the host's over it, each part and connector by its name on the board and by the one on the
/// joined boards
pub(crate) fn of_board<'c>(host: &'c Config, design: &Design, board: BoardId) -> Cow<'c, Config> {
    let Some((_, def)) = def_of(host, design, board) else {
        return Cow::Borrowed(host);
    };
    let name = &design.board(board).name;
    let mut config = alone(host, def);
    for (pattern, pins) in &host.functions {
        let key = format!("functions.{}", toml_key(pattern));
        config.functions.insert(pattern.clone(), pins.clone());
        config.origins.insert(key.clone(), stated(host, key));
    }
    // A name in the board's own file or schematic means the board's own entry
    for (entry, internals) in &host.internals {
        let own = config.internals.entry(entry.clone());
        own.or_insert_with(|| internals.clone());
    }
    let mut parts = std::mem::take(&mut config.parts);
    lay_over(&mut config, host, name, &mut parts, &host.parts);
    config.parts = parts;
    let mut connectors = std::mem::take(&mut config.connectors);
    lay_over(&mut config, host, name, &mut connectors, &host.connectors);
    config.connectors = connectors;
    Cow::Owned(config)
}

/// A key of `config`'s own file
fn stated(config: &Config, key: String) -> Stated {
    let file = config.file.clone().unwrap_or_default();
    Stated { file, key }
}

/// What a project file states about an item of a board under its designator
trait ByDesignator: Clone + Default {
    const SECTION: &'static str;
    /// The keys it states, below the item's
    fn keys(&self) -> Vec<String>;
    fn overlay(&mut self, other: &Self);
}

impl ByDesignator for PartSettings {
    const SECTION: &'static str = "parts";

    fn keys(&self) -> Vec<String> {
        self.stated()
    }

    fn overlay(&mut self, other: &Self) {
        PartSettings::overlay(self, other);
    }
}

impl ByDesignator for ConnectorFacts {
    const SECTION: &'static str = "connectors";

    fn keys(&self) -> Vec<String> {
        let keys = ConnectorFacts::KEYS.iter().filter(|k| self.sets(k));
        keys.map(|k| (*k).to_owned()).collect()
    }

    fn overlay(&mut self, other: &Self) {
        ConnectorFacts::overlay(self, other);
    }
}

/// Lays what the `host` states about the items of the linked `board` over what the board's own file states, `own`,
/// and lists every item under its name on the joined boards too
fn lay_over<T: ByDesignator>(
    config: &mut Config,
    host: &Config,
    board: &str,
    own: &mut BTreeMap<String, T>,
    of_host: &BTreeMap<String, T>,
) {
    let section = T::SECTION;
    for reference in own.keys() {
        let key = |name: &str| format!("{section}.{}", toml_key(name));
        let from = stated(config, key(reference));
        let joined = key(&designator(board, false, reference));
        config.origins.insert(joined, from);
    }
    for (name, facts) in of_host {
        let Some((on, reference)) = name.rsplit_once('/') else {
            continue;
        };
        if on != board {
            continue;
        }
        let from = format!("{section}.{}", toml_key(name));
        for key in facts.keys() {
            let source = stated(host, format!("{from}.{key}"));
            for at in [&format!("{section}.{}", toml_key(reference)), &from] {
                config.origins.insert(format!("{at}.{key}"), source.clone());
            }
        }
        own.entry(reference.to_owned()).or_default().overlay(facts);
    }
    let joined: Vec<(String, T)> = own
        .iter()
        .map(|(reference, facts)| (designator(board, false, reference), facts.clone()))
        .collect();
    own.extend(joined);
}

/// What one board is judged with
#[derive(Clone, Debug)]
pub(crate) struct BoardSettings {
    pub config: Config,
    pub parts: Option<Arc<PartsLock>>,
}

/// What the boards of a design are judged with, each by itself
pub(crate) struct Settings<'d> {
    pub boards: Vec<BoardSettings>,
    design: &'d Design,
    variant: Option<&'d str>,
    /// The part data of each board, by its own part files
    part_data: OnceLock<Vec<BoardParts>>,
}

/// What the boards of a design joined into one are judged with
pub(crate) struct Joint {
    pub config: Config,
    pub parts: Option<Arc<PartsLock>>,
    pub part_data: BoardParts,
    /// Voltages that two project files state for one net and that cannot both hold
    pub notes: Vec<String>,
}

impl<'d> Settings<'d> {
    /// The settings of the boards of `design`, joined as `map` says
    pub fn new(design: &'d Design, map: Option<&SystemMap>, opts: &'d RunOptions) -> Settings<'d> {
        let ids = (0..design.boards.len()).map(BoardId::from_index);
        let boards = ids.map(|id| BoardSettings {
            config: of_board(&opts.config, design, id).into_owned(),
            parts: match def_of(&opts.config, design, id) {
                Some((_, def)) => def.project.parts.clone(),
                None => opts.parts.clone(),
            },
        });
        let mut settings = Settings {
            boards: boards.collect(),
            design,
            variant: opts.variant.as_deref(),
            part_data: OnceLock::new(),
        };
        if let Some(map) = map {
            settings.state_joined_nets(map, &opts.config);
        }
        settings
    }

    /// Lays what the host states about the nets of the linked boards, by any name of a joined net, over their own files
    fn state_joined_nets(&mut self, map: &SystemMap, host: &Config) {
        for net in map.nets() {
            let members = map.members(net);
            let of_host = by_host(self.design, host, members);
            if of_host.is_empty() {
                continue;
            }
            for &(board, own) in members {
                if def_of(host, self.design, board).is_none() {
                    continue;
                }
                let config = &mut self.boards[board.index()].config;
                let name = &self.design.board(board).net(own).name;
                let mut facts = Facts::default();
                for source in &of_host {
                    facts.add(config, name, source);
                }
                let mine = config.nets.entry(name.clone()).or_default();
                mine.overlay(&facts.facts);
            }
        }
    }

    /// The settings of the boards joined as `map` says
    pub fn joint(&self, map: &SystemMap, opts: &RunOptions) -> Joint {
        let host = &opts.config;
        let mut config = host.clone();
        let mut parts = opts.parts.clone();
        let mut notes = Vec::new();
        for (i, own) in self.boards.iter().enumerate() {
            let id = BoardId::from_index(i);
            if def_of(host, self.design, id).is_none() {
                continue;
            }
            let name = &self.design.board(id).name;
            let prefix = format!("{name}/");
            let of = &own.config;
            let intent = LinkedIntent {
                intent: of.intent.clone(),
                file: of.file.clone(),
            };
            config.linked_intents.insert(name.clone(), intent);
            let of_parts = of.parts.iter().filter(|(k, _)| k.starts_with(&prefix));
            config
                .parts
                .extend(of_parts.map(|(k, v)| (k.clone(), v.clone())));
            let of_connectors = of.connectors.iter().filter(|(k, _)| k.starts_with(&prefix));
            config
                .connectors
                .extend(of_connectors.map(|(k, v)| (k.clone(), v.clone())));
            let origins = of.origins.iter().filter(|(k, _)| {
                [PartSettings::SECTION, ConnectorFacts::SECTION]
                    .iter()
                    .any(|s| k.starts_with(&format!("{s}.\"{prefix}")))
            });
            config
                .origins
                .extend(origins.map(|(k, v)| (k.clone(), v.clone())));
            if let Some(own) = &own.parts {
                match &mut parts {
                    Some(parts) => Arc::make_mut(parts).add_missing(own),
                    None => parts = Some(own.clone()),
                }
            }
        }
        let flat = |net: NetId| -> String { self.joined_name(map, net) };
        for net in map.nets() {
            let members = map.members(net);
            let mut sources = by_host(self.design, host, members);
            sources.extend(self.by_linked(host, members));
            if sources.is_empty() {
                continue;
            }
            let name = flat(net);
            notes.extend(contradiction(&name, &sources));
            let mut facts = Facts::default();
            for source in &sources {
                facts.add(&mut config, &name, source);
            }
            config.nets.insert(name, facts.facts);
        }
        Joint {
            config,
            parts,
            part_data: self.joined_part_data(map),
            notes,
        }
    }

    /// The name of a joined net that its settings go by
    fn joined_name(&self, map: &SystemMap, net: NetId) -> String {
        let (board, own) = map.members(net)[0];
        let b = self.design.board(board);
        let name = net_name(&b.name, board.index() == 0, &b.net(own).name);
        primary_name(&name).to_owned()
    }

    /// What the linked boards' own files state about the nets a joined net is made of
    fn by_linked<'s>(&'s self, host: &'s Config, members: &[(BoardId, NetId)]) -> Vec<Source<'s>> {
        let stated = members.iter().filter_map(|&(board, net)| {
            let (_, def) = def_of(host, self.design, board)?;
            let config = &def.project.config;
            let b = self.design.board(board);
            let own = &b.net(net).name;
            Some(Source {
                file: config.file.as_deref().unwrap_or_default(),
                name: own.clone(),
                on: net_name(&b.name, false, own),
                facts: config.nets.get(own)?,
            })
        });
        stated.collect()
    }

    /// The part data of the joined boards: each part's by its own board's part files
    fn joined_part_data(&self, map: &SystemMap) -> BoardParts {
        let boards = self.part_data.get_or_init(|| {
            let of = |(b, s): (&'d Board, &BoardSettings)| {
                let variant = self.variant.and_then(|v| b.variant_by_name(v));
                BoardParts::of(b.view(variant), &s.config.part_files)
            };
            self.design
                .boards
                .iter()
                .zip(&self.boards)
                .map(of)
                .collect()
        });
        let entries = map.parts().filter_map(|part| {
            let Subject::Part(board, own) = map.subject(Subject::Part(BoardId(0), part)) else {
                return None;
            };
            Some((part, boards[board.index()].get(own)?.clone()))
        });
        BoardParts {
            entries: entries.collect::<BTreeMap<PartId, _>>(),
            // What is wrong with a linked board's part files is for a check of that board
            errors: boards.first().map_or_else(Vec::new, |b| b.errors.clone()),
        }
    }
}

/// What one project file states about a net
struct Source<'s> {
    file: &'s str,
    /// The net's name in that file
    name: String,
    /// The net's name on the joined boards
    on: String,
    facts: &'s NetFacts,
}

/// What the host's file states about the nets a joined net is made of: about its own first
fn by_host<'s>(design: &Design, host: &'s Config, members: &[(BoardId, NetId)]) -> Vec<Source<'s>> {
    if host.nets.is_empty() {
        return Vec::new();
    }
    let mut members: Vec<(BoardId, NetId)> = members.to_vec();
    members.sort_by_key(|(board, _)| *board);
    let stated = members.into_iter().filter_map(|(board, net)| {
        let b = design.board(board);
        let name = net_name(&b.name, board.index() == 0, &b.net(net).name);
        Some(Source {
            file: host.file.as_deref().unwrap_or_default(),
            facts: host.nets.get(&name)?,
            on: name.clone(),
            name,
        })
    });
    stated.collect()
}

/// The facts of several sources about one net, the first that states a fact holds
#[derive(Default)]
struct Facts {
    facts: NetFacts,
}

impl Facts {
    /// Adds what `source` states and no source before it did, for the net `name` of `config`
    fn add(&mut self, config: &mut Config, name: &str, source: &Source) {
        for fact in NetFacts::KEYS {
            if source.facts.sets(fact) && !self.facts.sets(fact) {
                let from = Stated {
                    file: source.file.to_owned(),
                    key: format!("nets.{}.{fact}", toml_key(&source.name)),
                };
                let key = format!("nets.{}.{fact}", toml_key(name));
                config.origins.insert(key, from);
            }
        }
        let mut facts = source.facts.clone();
        facts.overlay(&self.facts);
        self.facts = facts;
    }
}

/// Voltages that the sources state for one net and that cannot both hold, against the first that states one
fn contradiction(net: &str, sources: &[Source]) -> Vec<String> {
    let mut stated = sources
        .iter()
        .filter_map(|s| Some((s, s.facts.voltage.as_ref()?)));
    let Some((first, holds)) = stated.next() else {
        return Vec::new();
    };
    let at_odds = |v: &NetVoltage| v.max < holds.min || holds.max < v.min;
    stated
        .filter(|(_, v)| at_odds(v))
        .map(|(other, v)| {
            format!(
                "net {net} joins two stated voltages: {holds} by {} (nets.{}), {v} by {} (nets.{}); {holds} is used",
                first.file,
                toml_key(&first.name),
                other.file,
                toml_key(&other.name),
            ) + &match other.on == other.name {
                true => String::new(),
                false => format!(", {} is {}", toml_key(&other.name), other.on),
            }
        })
        .collect()
}
