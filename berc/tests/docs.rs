//! The berc commands that the book and the agent skills show: each is one the command line takes

use std::path::{Path, PathBuf};

fn markdown(folder: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).expect("a folder") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            markdown(&path, out);
        } else if path.extension().is_some_and(|e| e == "md") {
            out.push(path);
        }
    }
}

/// The words of a command line up to a pipe, a redirection, a comment or the next command
fn words(line: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut quote = None;
    for c in line.chars() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => word.push(c),
            None => match c {
                '\'' | '"' => quote = Some(c),
                '|' | '>' | ';' | '&' => break,
                '#' if word.is_empty() => break,
                ' ' => words.extend((!word.is_empty()).then(|| std::mem::take(&mut word))),
                _ => word.push(c),
            },
        }
    }
    words.extend((!word.is_empty()).then_some(word));
    words
}

/// The berc command lines in the shell blocks of a page: each line of `sh`, those after a `$` in `console`. A usage
/// line with `[OPTIONS]` is none.
fn commands(text: &str) -> Vec<String> {
    let mut prompt = None;
    let mut fenced = false;
    let mut out = Vec::new();
    for line in text.replace("\\\n", " ").lines() {
        let line = line.trim();
        if let Some(language) = line.strip_prefix("```") {
            prompt = match language {
                "sh" if !fenced => Some(""),
                "console" if !fenced => Some("$ "),
                _ => None,
            };
            fenced = !fenced;
        } else if let Some(line) = prompt.and_then(|p| line.strip_prefix(p)) {
            out.push(line.to_owned());
        }
    }
    out.retain(|l| l.starts_with("berc ") && !l.contains(['[', '<']));
    out
}

#[test]
fn every_command_shown_is_one_berc_takes() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut pages = vec![root.join("README.md")];
    markdown(&root.join("docs"), &mut pages);
    markdown(&root.join(".agents/skills"), &mut pages);
    let mut seen = 0;
    let mut wrong = Vec::new();
    for page in pages {
        let text = std::fs::read_to_string(&page).expect("a page");
        for line in commands(&text) {
            seen += 1;
            if let Err(e) = berc::cli::command().try_get_matches_from(words(&line))
                && e.use_stderr()
            {
                let why = e.to_string();
                let why = why.lines().next().unwrap_or_default();
                wrong.push(format!("{}: {line}\n    {why}", page.display()));
            }
        }
    }
    assert!(seen > 100, "only {seen} commands found");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
