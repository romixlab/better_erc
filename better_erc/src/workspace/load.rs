//! One load of a project: the files it rests on, the open and the check, and whether the files stayed the same
//! meanwhile.

use super::cache::{BoardCache, CachedOpen};
use super::inputs::Inputs;
use super::snapshot::Snapshot;
use super::{LoadError, OpenSpec, ProjectName};
use crate::review;
use erc_checks::link::LinkedKind;
use erc_checks::project_file::{
    FALLBACK_NAME, FILE_SIZE_BYTES_MAX, ProjectFile, candidate_names, part_files,
};
use erc_checks::{Project, Stage};
use erc_model::{DirFiles, Files};
use std::io::Read;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// What a load came to
pub(super) struct Loaded {
    pub result: Result<Snapshot, LoadError>,
    /// The files the result rests on, as they were read
    pub inputs: Inputs,
}

/// Loads a project, again when its files change under it, at most `tries_max` times
pub(super) fn load(
    spec: &OpenSpec,
    name: &ProjectName,
    cache: &Arc<BoardCache>,
    tries_max: u32,
    progress: &mut dyn FnMut(Stage),
) -> Loaded {
    let mut tries = 1;
    loop {
        let mut inputs = planned(spec);
        let source = Arc::new(CachedOpen::new(cache.clone(), spec));
        let result = catch_unwind(AssertUnwindSafe(|| {
            open(spec, name, source.clone(), progress)
        }))
        .unwrap_or_else(|panic| Err(LoadError::Panicked(message(panic.as_ref()))));
        let imports = source.inputs();
        let agree = inputs.agrees(&imports);
        inputs.extend(&imports);
        if agree && inputs.read_again() == inputs {
            return Loaded { result, inputs };
        }
        if tries >= tries_max {
            return Loaded {
                result: Err(LoadError::Changing { tries }),
                inputs,
            };
        }
        tries += 1;
    }
}

fn open(
    spec: &OpenSpec,
    name: &ProjectName,
    source: Arc<CachedOpen>,
    progress: &mut dyn FnMut(Stage),
) -> Result<Snapshot, LoadError> {
    let mut options = spec.open.clone();
    options.boards = Some(source);
    let project = if spec.others.is_empty() {
        Project::open_with(&spec.path, &options, progress)?
    } else {
        Project::open_files(&spec.path, &spec.others, &options, progress)?
    };
    progress(Stage::Checking);
    Ok(Snapshot::of(name, project, spec))
}

/// The text of a panic
fn message(panic: &(dyn std::any::Any + Send)) -> String {
    let text = panic.downcast_ref::<String>().map(String::as_str);
    text.or_else(|| panic.downcast_ref::<&str>().copied())
        .unwrap_or("no message")
        .to_owned()
}

/// The files an open reads besides the imports: the project file, what it names, the review file, the parts snapshot
/// and part files. The imports tell what they read themselves.
fn planned(spec: &OpenSpec) -> Inputs {
    let path = spec.path.as_path();
    let mut files: Vec<PathBuf> = spec.others.clone();
    let mut dirs: Vec<PathBuf> = Vec::new();
    let (dir, settings) = if path.is_dir() {
        // Which design it holds is known after the open: the project file of each
        dirs.push(path.to_path_buf());
        let names = DirFiles(path.to_path_buf()).list();
        let reviews = names.iter().filter(|n| n.ends_with(".review.toml"));
        files.extend(reviews.map(|n| path.join(n)));
        let own = names.into_iter().filter(|n| n.ends_with(".berc.toml"));
        let settings: Vec<String> = own.chain([FALLBACK_NAME.to_owned()]).collect();
        (path.to_path_buf(), settings)
    } else {
        files.push(path.to_path_buf());
        let dir = path.parent().unwrap_or(Path::new("")).to_path_buf();
        let main = path.file_name().unwrap_or_default().to_string_lossy();
        files.push(dir.join(review::file_name(&main)));
        (dir, candidate_names(&main).to_vec())
    };
    files.push(dir.join(erc_parts::lock::FILE_NAME));
    let parts = dir.join(part_files::DIR);
    let part_files = DirFiles(parts.clone()).list();
    files.extend(part_files.iter().map(|f| parts.join(f)));
    dirs.push(parts);
    // The hash of a project file is taken before it is read for what it names
    let mut inputs = Inputs::default();
    for name in &settings {
        let file = dir.join(name);
        inputs.extend(&Inputs::read([file.as_path()], []));
        // The open reports what is wrong with it
        let Some(settings) = text(&file).and_then(|t| ProjectFile::parse(name, &t).ok()) else {
            continue;
        };
        files.push(dir.join(settings.parts.lock_path()));
        let named = settings.config.paths.values().flatten();
        files.extend(named.map(|p| dir.join(p)));
        for linked in settings.config.linked.values() {
            let path = dir.join(&linked.path);
            match linked.kind {
                LinkedKind::Project => dirs.push(path.clone()),
                LinkedKind::Schematic => files.push(path.clone()),
            }
            inputs.extend(&own_settings(&path));
        }
    }
    inputs.extend(&Inputs::read(
        files.iter().map(PathBuf::as_path),
        dirs.iter().map(PathBuf::as_path),
    ));
    inputs
}

/// What a linked board's own project brings besides the design (CFG-14): its project files, and the parts snapshot and
/// the files they name
fn own_settings(linked: &Path) -> Inputs {
    let (dir, names) = if linked.is_dir() {
        let names = DirFiles(linked.to_path_buf()).list().into_iter();
        let own = names.filter(|n| n.ends_with(".berc.toml"));
        let names = own.chain([FALLBACK_NAME.to_owned()]).collect();
        (linked.to_path_buf(), names)
    } else {
        let main = linked.file_name().unwrap_or_default().to_string_lossy();
        let dir = linked.parent().unwrap_or(Path::new("")).to_path_buf();
        (dir, candidate_names(&main).to_vec())
    };
    let parts = dir.join(part_files::DIR);
    let mut files = vec![dir.join(erc_parts::lock::FILE_NAME)];
    files.extend(DirFiles(parts.clone()).list().iter().map(|f| parts.join(f)));
    let mut inputs = Inputs::default();
    for name in &names {
        let file = dir.join(name);
        inputs.extend(&Inputs::read([file.as_path()], []));
        let Some(settings) = text(&file).and_then(|t| ProjectFile::parse(name, &t).ok()) else {
            continue;
        };
        files.push(dir.join(settings.parts.lock_path()));
        let named = settings.config.paths.values().flatten();
        files.extend(named.map(|p| dir.join(p)));
    }
    inputs.extend(&Inputs::read(
        files.iter().map(PathBuf::as_path),
        [parts.as_path()],
    ));
    inputs
}

/// The text of a project file, when it is one the open takes
fn text(path: &Path) -> Option<String> {
    let mut text = String::new();
    let file = std::fs::File::open(path).ok()?;
    file.take(FILE_SIZE_BYTES_MAX + 1)
        .read_to_string(&mut text)
        .ok()?;
    (text.len() as u64 <= FILE_SIZE_BYTES_MAX).then_some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A schematic in a fresh directory
    fn board(test: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("berc-load-{}-{test}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let from = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../test_schematics/sources/rail-1_unpowered_pins.kicad_sch");
        let to = dir.join("board.kicad_sch");
        std::fs::copy(from, &to).unwrap();
        to
    }

    /// Loads `path` with a write to it while the checks run, in the first `changes` tries
    fn load_changing(path: &Path, changes: usize) -> (Loaded, usize) {
        let name = ProjectName::new("board").unwrap();
        let cache = Arc::new(BoardCache::new(4));
        let mut tries = 0;
        let loaded = load(&OpenSpec::new(path), &name, &cache, 3, &mut |stage| {
            if stage == Stage::Checking {
                tries += 1;
                if tries <= changes {
                    let mut text = std::fs::read_to_string(path).unwrap();
                    text.push('\n');
                    std::fs::write(path, text).unwrap();
                }
            }
        });
        (loaded, tries)
    }

    #[test]
    fn files_that_change_under_a_load_start_it_over() {
        let path = board("once");
        let (loaded, tries) = load_changing(&path, 1);
        assert!(loaded.result.is_ok());
        assert_eq!(tries, 2);
        assert_eq!(loaded.inputs.read_again(), loaded.inputs);

        let (loaded, tries) = load_changing(&path, usize::MAX);
        assert!(matches!(
            loaded.result,
            Err(LoadError::Changing { tries: 3 })
        ));
        assert_eq!(tries, 3);
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }
}
