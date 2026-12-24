//! What a finding on joined boards is called (CFG-14).
//!
//! A joined net goes by the names of all its members (`GND = sensor/GND`), so each link renames it. A fingerprint
//! takes the name the net has on the host, else on the linked board that names it: it stays the same whatever is
//! linked, and so do waivers, baselines and short ids. The message and the subjects keep the full name.

use super::LinkedDef;
use super::settings::def_of;
use crate::ctx::Config;
use crate::finding::{Finding, subject_ref};
use erc_model::system::{JOIN, SystemMap, net_name};
use erc_model::{BoardId, Design, Subject};
use std::borrow::Cow;

/// Points a finding on the joined boards back at the boards' own items, and names it by them. It is reported under
/// the board all its subjects are on, else under the host.
pub(crate) fn map_back(f: &mut Finding, map: &SystemMap, design: &Design, config: &Config) {
    let was = f.fingerprint.clone();
    let mut names: Vec<String> = Vec::with_capacity(f.subjects.len());
    let (mut is_renamed, mut is_joint) = (false, false);
    for s in &f.subjects {
        let mut name = s.to_string();
        if let Subject::Net(_, net) = s.subject
            && s.kind == "net"
            && let members = map.members(net)
            && members.len() > 1
        {
            is_joint = true;
            let (board, own) = named_by(members);
            let b = design.board(board);
            name = format!(
                "net {}",
                net_name(&b.name, board.index() == 0, &b.net(own).name)
            );
            is_renamed |= name != s.to_string();
        }
        names.push(name);
    }
    if is_renamed {
        f.fingerprint = fingerprint(&f.check, names, key_of(&was));
    }
    let board_of = |f: &Finding| {
        let mut boards = f.subjects.iter().map(|s| s.subject.board());
        let first = boards.next()?;
        boards.all(|b| b == first).then_some(first)
    };
    let covered = f.covers.iter().flatten();
    let named = f.subjects.iter().chain(&f.related).chain(covered);
    let own: Vec<Subject> = named
        .map(|s| match s.subject {
            Subject::Net(_, net) => {
                let (board, net) = named_by(map.members(net));
                Subject::Net(board, net)
            }
            other => map.subject(other),
        })
        .collect();
    let before: Vec<BoardId> = f
        .subjects
        .iter()
        .map(|s| map.subject(s.subject).board())
        .collect();
    let covered = f.covers.iter_mut().flatten();
    let named = f.subjects.iter_mut().chain(&mut f.related).chain(covered);
    for (s, own) in named.zip(own) {
        s.subject = own;
    }
    let flat = f.board.clone();
    let on = board_of(f);
    if let Some(board) = on {
        design.board(board).name.clone_into(&mut f.board);
    }
    if is_renamed {
        let board = match before.split_first() {
            Some((first, rest)) if rest.iter().all(|b| b == first) => {
                design.board(*first).name.clone()
            }
            _ => flat,
        };
        f.identity.earlier = Some((board, was));
    }
    if let Some(board) = on
        && !is_joint
        && let Some((_, def)) = def_of(config, design, board)
    {
        f.identity.by_itself = by_itself(f, design, board, def);
    }
}

/// The member that a joined net is known by: the host's, else the one that names it
fn named_by(members: &[(BoardId, erc_model::NetId)]) -> (BoardId, erc_model::NetId) {
    let host = members.iter().find(|(board, _)| board.index() == 0);
    *host.unwrap_or(&members[0])
}

/// The fingerprint that a finding wholly on the linked `board` has when that board is checked by itself
pub(super) fn by_itself(
    f: &Finding,
    design: &Design,
    board: BoardId,
    def: &LinkedDef,
) -> Option<String> {
    let b = design.board(board);
    let original = &def.board.as_ref()?.name;
    let prefix = format!("{}/", b.name);
    let names = f
        .subjects
        .iter()
        .map(|s| match (s.kind.as_str(), s.subject) {
            ("board", _) => format!("board {original}"),
            ("item", _) => format!("item {}", s.name.replace(&prefix, "")),
            (_, subject) => subject_ref(b, subject).to_string(),
        });
    Some(fingerprint(
        &f.check,
        names.collect(),
        key_of(&f.fingerprint),
    ))
}

fn fingerprint(check: &str, mut names: Vec<String>, key: &str) -> String {
    names.sort();
    format!("{check}:{}{key}", names.join("|"))
}

/// The key hash at the end of a fingerprint with its `@`, empty without one
fn key_of(fingerprint: &str) -> &str {
    const HASH_LEN: usize = 8;
    let at = fingerprint.len().saturating_sub(HASH_LEN + 1);
    match fingerprint.get(at..) {
        Some(tail)
            if tail
                .strip_prefix('@')
                .is_some_and(|hash| hash.bytes().all(|b| b.is_ascii_hexdigit())) =>
        {
            tail
        }
        _ => "",
    }
}

/// A fingerprint with each joined net by its first member only: `GND = sensor/GND` was the net's name in waivers and
/// baselines written before CFG-14
fn first_members(fingerprint: &str) -> Cow<'_, str> {
    if !fingerprint.contains(JOIN) {
        return Cow::Borrowed(fingerprint);
    }
    let key = key_of(fingerprint);
    let names = &fingerprint[..fingerprint.len() - key.len()];
    let (check, names) = names.split_once(':').unwrap_or(("", names));
    let names = names.split('|').map(|name| match name.split_once(JOIN) {
        Some((first, _)) => first.to_owned(),
        None => name.to_owned(),
    });
    // The order of the names went by the full ones
    Cow::Owned(self::fingerprint(check, names.collect(), key))
}

/// The board and fingerprint of a finding of a stored report, as [`keys`] gives them for a finding of this run
pub(crate) fn stored_key(f: &Finding) -> (String, String) {
    let fingerprint = first_members(&f.fingerprint).into_owned();
    (f.board.clone(), fingerprint)
}

/// What [`stored_key`] gives for the finding in a report of today, and in one written before CFG-14
pub(crate) fn keys(f: &Finding) -> impl Iterator<Item = (String, String)> + use<> {
    let earlier = f.identity.earlier.as_ref();
    let earlier = earlier.map(|(board, was)| (board.clone(), first_members(was).into_owned()));
    std::iter::once(stored_key(f)).chain(earlier)
}

/// Whether `fingerprint`, of `board` when it names one, means the finding: as it is now, or as it was written before
/// CFG-14
pub(crate) fn means(f: &Finding, fingerprint: &str, board: Option<&str>) -> bool {
    let wanted = first_members(fingerprint);
    keys(f).any(|(of, known)| known == *wanted && board.is_none_or(|b| b == of))
}
