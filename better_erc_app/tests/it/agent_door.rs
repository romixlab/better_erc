//! The open design for the agents the app starts: a fake agent leaves its variables in a file, and the test takes its
//! place.
#![cfg(unix)]

use crate::agent::{App, click, design_folder, screen, type_line, wait_for, with_bridge};
use crate::support::settle_until;
use better_erc_app::agent::commands;
use egui_kittest::kittest::Queryable;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::time::Duration;

/// Keeps its variables and arguments beside itself, then waits
const AGENT: &str = r#"#!/bin/sh
here=$(dirname "$0")
printf '%s\n%s\n' "$BETTER_ERC_AGENT_SOCKET" "$BETTER_ERC_AGENT_TOKEN" > "$here/variables"
printf '%s\n' "$@" > "$here/arguments"
echo "ready."
while read -r line; do exit 0; done
"#;

fn bridge_program() -> PathBuf {
    env!("CARGO_BIN_EXE_better_erc").into()
}

/// The app with the program `name` at work, started with the button `start`
fn started(scratch: &str, name: &str, start: &str) -> App {
    let mut h = with_bridge(scratch, &[name], AGENT, Some(bridge_program()));
    click(&mut h, start);
    wait_for(&mut h, "ready.");
    h
}

fn lines(h: &App, file: &str) -> Vec<String> {
    let file = design_folder(h).join("programs").join(file);
    let text = std::fs::read_to_string(file).unwrap();
    text.lines().map(str::to_owned).collect()
}

/// The socket and the token of the agent
fn variables(h: &App) -> [String; 2] {
    lines(h, "variables").try_into().unwrap()
}

/// The app's program as the server of an agent
struct Server {
    process: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
}

impl Server {
    fn start([socket, token]: &[String; 2]) -> Server {
        let mut process = Command::new(bridge_program())
            .arg("--agent-bridge")
            .env("BETTER_ERC_AGENT_SOCKET", socket)
            .env("BETTER_ERC_AGENT_TOKEN", token)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        Server {
            input: process.stdin.take().unwrap(),
            output: BufReader::new(process.stdout.take().unwrap()),
            process,
        }
    }

    /// The answer to a request; `None` when the server has gone
    fn ask(&mut self, method: &str, params: Value) -> Option<Value> {
        let request = json!({ "jsonrpc": "2.0", "id": 7, "method": method, "params": params });
        writeln!(self.input, "{request}").ok()?;
        let mut line = String::new();
        self.output.read_line(&mut line).unwrap();
        let answer: Value = serde_json::from_str(&line).ok()?;
        assert_eq!(answer["id"], 7);
        Some(answer["result"].clone())
    }

    /// What a command answers, or its refusal
    fn call(&mut self, name: &str, arguments: Value) -> Result<Value, String> {
        let params = json!({ "name": name, "arguments": arguments });
        let result = self.ask("tools/call", params).unwrap();
        let text = result["content"][0]["text"].as_str().unwrap().to_owned();
        if result["isError"] == true {
            return Err(text);
        }
        Ok(serde_json::from_str(&text).unwrap())
    }

    /// Its exit code and what it said of its end
    fn end(mut self) -> (Option<i32>, String) {
        drop(self.input);
        let code = self.process.wait().unwrap().code();
        let mut said = String::new();
        let mut errors = self.process.stderr.take().unwrap();
        errors.read_to_string(&mut said).unwrap();
        (code, said)
    }
}

#[test]
fn an_agent_is_told_of_every_command() {
    let h = started("agent-tools", "claude", "Start Claude");
    let arguments = lines(&h, "arguments");
    assert_eq!(arguments[0], "--mcp-config");
    let [_, token] = variables(&h);
    assert!(!arguments.join(" ").contains(&token));
    assert!(!screen(&h).contains(&token));

    let mut server = Server::start(&variables(&h));
    let met = server.ask("initialize", json!({ "protocolVersion": "2025-06-18" }));
    assert_eq!(met.unwrap()["serverInfo"]["name"], "better_erc");
    let tools = server.ask("tools/list", json!({})).unwrap();
    let tools = tools["tools"].as_array().unwrap();
    let names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
    let expected = commands();
    let expected: Vec<&str> = expected.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, expected);
    assert_eq!(server.end(), (Some(0), String::new()));
}

#[test]
fn an_agent_reads_the_design_and_steers_the_app() {
    let h = started("agent-asks", "codex", "Start Codex");
    let session = h.state().session().clone();
    let mut server = Server::start(&variables(&h));

    let projects = server.call("projects", json!({})).unwrap();
    assert_eq!(projects[0]["is_yours"], true);
    assert_eq!(projects[0]["is_current"], true);
    for query in ["findings", "parts", "nets", "power"] {
        let answer = server.call(query, json!({})).unwrap();
        assert!(
            answer["rows"][0].is_object() || query == "power",
            "{query}: {answer}"
        );
        let rows = answer["rows"].as_array().unwrap().len();
        assert!(
            rows <= answer["total"].as_u64().unwrap() as usize,
            "{query}"
        );
    }
    let found = server
        .call("findings", json!({ "checks": ["I2C-10"] }))
        .unwrap();
    assert!(found["total"].as_u64().unwrap() > 0, "{found}");
    let calculations = server.call("calculations", json!({})).unwrap();
    assert!(!calculations.as_array().unwrap().is_empty());

    let parts = server.call("parts", json!({})).unwrap();
    let total = parts["total"].as_u64().unwrap();
    let rest = server.call("parts", json!({ "skip": total })).unwrap();
    assert_eq!(rest["rows"], json!([]));
    let part = parts["rows"][0]["part"]["item"].as_str().unwrap();
    server.call("part", json!({ "item": part })).unwrap();
    server.call("select", json!({ "items": [part] })).unwrap();
    let selected: Vec<String> = session
        .focus()
        .selection
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(selected, [part]);
    let selection = server.call("selection", json!({})).unwrap();
    assert_eq!(selection["items"], json!([part]));

    // A drawn thing is no item of the design, and is selected as one; one that is not there is refused
    let (board, _) = part.split_once('/').unwrap();
    let title = format!("{board}/drawn:/:title:");
    let answer = server.call("select", json!({ "items": [title] })).unwrap();
    assert_eq!(answer["selected"], json!([title]));
    let selection = server.call("selection", json!({})).unwrap();
    assert_eq!(selection["items"], json!([title]));
    let gone = format!("{board}/drawn:/:wire:gone");
    let refused = server.call("select", json!({ "items": [gone] }));
    assert!(
        refused
            .unwrap_err()
            .contains("no open project has the item")
    );
    server.call("select", json!({ "items": [part] })).unwrap();

    server
        .call("set_scope", json!({ "boards": "all" }))
        .unwrap();
    assert_eq!(
        session.focus().scope,
        better_erc::workspace::Scope::Workspace
    );
    let shown = server.call("show_page", json!({ "page": "nets" }));
    assert_eq!(shown.unwrap(), json!({ "page": "nets" }));

    for (name, arguments) in [
        ("part", json!({ "item": "NOPE1" })),
        ("nets", json!({ "project": "not open" })),
        ("set_state", json!({ "state": "no such state" })),
        ("set_state", json!({ "switches": ["source:NOPE1"] })),
        ("set_state", json!({ "switches": ["J1 absent"] })),
        ("select", json!({ "items": 5 })),
    ] {
        assert!(server.call(name, arguments).is_err(), "{name}");
    }
    let after = server.call("selection", json!({})).unwrap();
    assert_eq!(
        after["items"],
        json!([part]),
        "a refused call selects nothing"
    );
}

/// What the app answers to a program that says `token` and asks at once
fn says(socket: &str, token: &str) -> String {
    let mut stream = UnixStream::connect(socket).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    // The app may close it before all is written
    stream
        .write_all(format!("{token}\n{{\"id\":1,\"method\":\"tools/list\"}}\n").as_bytes())
        .ok();
    let mut answer = String::new();
    stream.shutdown(std::net::Shutdown::Write).ok();
    // A connection closed with unread input ends in an error: nothing was answered then either
    stream.read_to_string(&mut answer).ok();
    answer
}

#[test]
fn a_program_without_the_token_learns_nothing() {
    let mut h = started("agent-token", "claude", "Start Claude");
    let [socket, token] = variables(&h);
    assert!(says(&socket, &token).contains("findings"));
    let wrong = "0".repeat(token.len());
    for wrong in [wrong.as_str(), "", &token[1..]] {
        assert_eq!(says(&socket, wrong), "", "{wrong:?}");
    }

    // With the agent's end its token is worth nothing, also on a connection it left open
    let mut server = Server::start(&[socket.clone(), token.clone()]);
    server.call("projects", json!({})).unwrap();
    type_line(&mut h, "bye");
    settle_until(&mut h, "the end", |h| {
        h.query_by_label("Start again").is_some()
    });
    assert_eq!(server.ask("ping", json!({})), None);
    let (code, said) = server.end();
    assert_eq!(code, Some(1));
    assert!(said.contains("start the agent again"), "{said}");
    assert_eq!(says(&socket, &token), "");

    // The next agent has a token of its own, and the socket goes with the app
    click(&mut h, "Start again");
    wait_for(&mut h, "ready.");
    assert_ne!(variables(&h)[1], token);
    drop(h);
    assert!(!std::path::Path::new(&socket).exists());
}

#[test]
fn a_shell_gets_neither_token_nor_socket() {
    let h = started("agent-shell-token", "fake-shell", "Start Shell");
    assert_eq!(variables(&h), ["", ""]);
    assert_eq!(lines(&h, "arguments"), [""], "no argument");
}

#[test]
fn a_bridge_without_an_agent_says_where_to_start_one() {
    let (code, said) = Server::start(&[String::new(), String::new()]).end();
    assert_eq!(code, Some(1));
    assert!(said.contains("Agent page"), "{said}");
}
