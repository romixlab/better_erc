//! What a linked board brings beside its schematic (CFG-14): its own project file, part files and parts snapshot,
//! read as a check of that board by itself reads them. Its links and states stay unread: they speak of the product
//! that board is the host of.

use crate::ctx::Config;
use crate::internals::Spec;
use crate::project::read_lock;
use crate::project_file::waiver::Waiver;
use crate::project_file::{self, ProjectFile};
use erc_model::DirFiles;
use erc_parts::PartsLock;
use std::path::Path;
use std::sync::Arc;

/// The settings a linked board is judged with, whatever it is linked to
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LinkedProject {
    /// What its project file states, by its own names, without links and states; the defaults without a file. Its
    /// [`Config::file`] is relative to the host's project directory
    pub config: Config,
    pub waivers: Vec<Waiver>,
    /// Its parts snapshot
    pub parts: Option<Arc<PartsLock>>,
}

/// Where a linked board's design is
pub(super) struct Place<'a> {
    /// Its directory
    pub dir: &'a Path,
    /// Its main file, in that directory
    pub main: &'a str,
    /// The directory as the host's project file writes it, empty for the host's own
    pub prefix: &'a str,
}

impl LinkedProject {
    /// Reads the settings of the board at `place`. `host` is the host's project file: a board in the same directory
    /// may fall back to that very file, which speaks of the host's nets and parts, so it is not the board's own.
    pub(super) fn read(place: &Place, host: Option<&Path>) -> Result<LinkedProject, String> {
        let own = project_file::find(place.dir, place.main)
            .filter(|name| host.is_none_or(|host| !is_same_file(host, &place.dir.join(name))));
        let file = own
            .map(|name| project_file::load(place.dir, &name))
            .transpose()
            .map_err(|e| e.to_string())?;
        let lock = file
            .as_ref()
            .map_or(erc_parts::lock::FILE_NAME, |f| f.parts.lock_path());
        let parts = read_lock(&DirFiles(place.dir.to_owned()), lock).map_err(|e| e.to_string())?;
        let ProjectFile {
            mut config,
            waivers,
            ..
        } = file.unwrap_or_default();
        config.read_paths(place.dir)?;
        // A part that stands for a board of its links is a plain connector here
        let linked = std::mem::take(&mut config.linked);
        for part in config.parts.values_mut() {
            let entry = part.internals.as_deref().and_then(Spec::parse);
            if entry.is_some_and(|spec| linked.contains_key(&spec.name)) {
                part.internals = None;
            }
        }
        config.states.clear();
        config.positions.clear();
        if !place.prefix.is_empty() {
            let files = [&mut config.file, &mut config.derating.file];
            for file in files.into_iter().flatten() {
                *file = format!("{}/{file}", place.prefix);
            }
        }
        Ok(LinkedProject {
            config,
            waivers,
            parts: parts.map(Arc::new),
        })
    }
}

fn is_same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}
