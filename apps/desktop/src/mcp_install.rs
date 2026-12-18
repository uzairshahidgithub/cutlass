//! Register this Cutlass binary as a local MCP server and install its
//! `cutlass-editor` skill in external AI coding agents.
//!
//! Settings › Assistant offers one-click connect rows for Antigravity / IDE,
//! Claude Code, OpenCode, and ChatGPT Codex (plus a Connect all button). A
//! click:
//! 1. Registers a local stdio MCP server named `cutlass` running this binary
//!    with `mcp` in the agent's own user config, preserving every other key
//!    and server.
//! 2. Installs `cutlass-editor/SKILL.md` into that agent's global skills
//!    directory so the agent immediately knows how to drive Cutlass's
//!    timeline, speech, vision, catalog, export, and skill tools from a prompt.
//!
//! Everything stays on this computer. No installer runs and nothing is
//! uploaded.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Map, Value};

/// The name under which Cutlass is registered in each agent's MCP config.
pub const SERVER: &str = "cutlass";

/// The folder name under each agent's global skills directory.
pub const SKILL_DIR: &str = "cutlass-editor";

/// The `SKILL.md` installed into each connected agent. Uses standard YAML
/// frontmatter compatible with Antigravity, Claude Code, OpenCode, Codex, and
/// `cutlass_agent::parse_skill_md`.
pub const CUTLASS_SKILL_MD: &str = r#"---
name: cutlass-editor
description: Edit real video projects in Cutlass over MCP — open or create timelines, probe media, transcribe speech, remove pauses, add captions, keyframes, effects, color, transitions, inspect rendered frames visually, chain custom skills, and export finished videos.
allowed-tools: project_list project_new project_open project_delete draft_query draft_apply draft_undo draft_redo player_seek player_play player_pause player_look media_probe speech_start speech_poll voice_start voice_poll beats_mark audio_normalize track_start track_poll select_object catalog_search package_ensure export_start export_poll sandbox_run skill_load mcp_call settings_get settings_set
keywords: video editor, cutlass, timeline, captions, subtitles, remove pauses, motion graphics, product demo, export, ffmpeg-free, mcp
---

# Cutlass Video Editor (MCP)

Use the `cutlass` MCP server to inspect, edit, verify, and export real video
projects from plain-language prompts. Every `draft_apply` is one atomic undo
step on the live Cutlass timeline.

## Core Workflow

1. **Open or create a project** (when `cutlass mcp` runs without a fixed path):
   - `project_list` — list Cutlass projects with ids, names, and lengths.
   - `project_open` — open an existing project by id or exact name.
   - `project_new` — create and open a new empty project.
2. **Always read before writing**:
   - `draft_query` with `"project"`, `"track <id>"`, `"segment <id>"`,
     `"range <start_us> <end_us>"`, `"materials"`, or `"material <id>"`.
   - Note the `revision` returned: every `draft_apply` must pass
     `expected_revision`, and stale revisions are refused.
   - All timeline times are **microseconds** (`1 s = 1_000_000`).
3. **Look up exact op schemas before first use**:
   - `draft_query` with `"ops"` lists all editing operations.
   - `draft_query` with `"ops add_text set_position set_transition"` returns
     the exact JSON shape for those ops.
4. **Apply edits atomically**:
   - `draft_apply` takes `{ "expected_revision": N, "requests": [...], "dry_run": false }`.
   - Use `dry_run: true` for large multi-cut combos before committing.
   - Use `request_id` if retrying after a lost response so edits are not duplicated.
   - Use `draft_undo` / `draft_redo` with the current revision to step history.
5. **Visually verify every visual edit**:
   - Call `player_look` (optional `"<time_us> [size=<px>|size=canvas]"`) to
     receive a rendered JPEG frame from the compositor.
   - Inspect text placement, margins, contrast, colors, masks, and effects, and
     fix anything off before finishing.
6. **Use built-in and custom skills**:
   - Call `skill_load` with `"list"` to discover all bundled and user-added
     Cutlass skills (`Remove pauses`, `Captions`, `Motion graphics`,
     `Product demo`, `Project setup`, plus any folders added in Cutlass
     Settings › Assistant › Skill folders).
   - Load the matching skill before big multi-step edits and follow its steps.
7. **Reuse external MCP tools configured inside Cutlass**:
   - Call `mcp_call` with `{"server":"<name>","tool":"tools/list"}` to discover
     tools from servers enabled inside Cutlass Settings › Assistant.

## Common Capabilities

- **Import & inspect media**: `media_probe` gives type, duration, resolution,
  and streams before importing/placing with `draft_apply`.
- **Speech, captions & voice**: `speech_start` / `speech_poll` for word-level
  timestamps (poll before editing or the job goes stale); `voice_start` /
  `voice_poll` for on-device text-to-speech; `beats_mark` and `audio_normalize`
  for music timing and loudness.
- **Effects, transitions & tracking**: `catalog_search` finds built-in filters,
  effects, transitions, and animations; `package_ensure` downloads packages;
  `track_start` / `track_poll` and `select_object` run on-device tracking and
  object cutouts.
- **Precision math & pause detection**: `sandbox_run` runs a safe Rhai script
  for computing silent gaps, cut offsets, or animation curves.
- **Export**: `export_start` (`"new <path> [size=<short side>] [lufs=<target>|off] [ceiling=<dBTP>|off]"`)
  and `export_poll` until finished. Check loudness with `export_start "loudness"`.
- **App settings**: `settings_get` / `settings_set` manage Cutlass's own model,
  MCP servers, and skill folders (project canvas/fps/clips use `draft_apply`).
"#;

/// An external AI coding agent that can drive Cutlass over MCP.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Client {
    Antigravity,
    Claude,
    OpenCode,
    Codex,
}

impl Client {
    /// All supported agents, in the order shown in Settings › Assistant.
    pub const ALL: [Self; 4] = [Self::Antigravity, Self::Claude, Self::OpenCode, Self::Codex];

    /// Short display name for cards and status messages.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Antigravity => "Antigravity / IDE",
            Self::Claude => "Claude Code",
            Self::OpenCode => "OpenCode",
            Self::Codex => "ChatGPT Codex",
        }
    }

    /// Relative config file path under the user's home directory, for display
    /// and tooltips.
    #[must_use]
    pub const fn config_hint(self) -> &'static str {
        match self {
            Self::Antigravity => "~/.gemini/config/mcp_config.json",
            Self::Claude => "~/.claude.json",
            Self::OpenCode => "~/.config/opencode/opencode.json",
            Self::Codex => "~/.codex/config.toml",
        }
    }

    /// Relative skill file path under the user's home directory, for display
    /// and tooltips.
    #[must_use]
    pub const fn skill_hint(self) -> &'static str {
        match self {
            Self::Antigravity => "~/.gemini/config/skills/cutlass-editor/SKILL.md",
            Self::Claude => "~/.claude/skills/cutlass-editor/SKILL.md",
            Self::OpenCode => "~/.config/opencode/skills/cutlass-editor/SKILL.md",
            Self::Codex => "~/.codex/skills/cutlass-editor/SKILL.md",
        }
    }

    const fn cli(self) -> Option<&'static str> {
        match self {
            Self::Claude => Some("claude"),
            Self::Codex => Some("codex"),
            // Antigravity's CLI has no `mcp add`, and OpenCode's JSON schema
            // is written directly so it works even when opencode is not on PATH.
            Self::Antigravity | Self::OpenCode => None,
        }
    }
}

/// Live connection state of one external agent.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ClientStatus {
    /// Cutlass's stdio MCP server entry exists in the agent's config.
    pub mcp: bool,
    /// The `cutlass-editor/SKILL.md` skill exists in the agent's skills dir.
    pub skill: bool,
    /// Last error from Connect or Disconnect, if any.
    pub error: Option<String>,
}

impl ClientStatus {
    /// True when both the MCP server and the editor skill are installed.
    #[must_use]
    pub const fn ready(&self) -> bool {
        self.mcp && self.skill && self.error.is_none()
    }

    /// True when either the MCP entry or the skill file is present.
    #[must_use]
    pub const fn any_installed(&self) -> bool {
        self.mcp || self.skill
    }

    /// Short human-readable status line for the Settings row.
    #[must_use]
    pub fn summary(&self) -> &str {
        if let Some(error) = &self.error {
            return error.as_str();
        }
        match (self.mcp, self.skill) {
            (true, true) => "MCP + skill ready",
            (true, false) => "MCP connected · click Sync to add skill",
            (false, true) => "Skill installed · click Sync to add MCP",
            (false, false) => "Not connected",
        }
    }

    /// Action label for the row's primary button.
    #[must_use]
    pub const fn action_label(&self) -> &'static str {
        if self.any_installed() {
            "Sync"
        } else {
            "Connect"
        }
    }
}

/// Cached status for all supported agents while Settings › Assistant is open.
#[derive(Default)]
pub struct ConnectState {
    checked: bool,
    statuses: Vec<(Client, ClientStatus)>,
}

impl ConnectState {
    /// Inspect each agent's config and skills directory once per dialog open.
    pub fn check(&mut self) {
        if self.checked {
            return;
        }
        self.checked = true;
        self.statuses = Client::ALL
            .into_iter()
            .map(|client| (client, inspect(client)))
            .collect();
    }

    /// Forget cached state so reopening Settings reads disk again.
    pub fn clear(&mut self) {
        self.checked = false;
        self.statuses.clear();
    }

    /// Current status for `client`.
    #[must_use]
    pub fn status(&self, client: Client) -> ClientStatus {
        self.statuses
            .iter()
            .find(|(who, _)| *who == client)
            .map_or_else(ClientStatus::default, |(_, status)| status.clone())
    }

    /// Count of agents with both MCP and skill ready.
    #[must_use]
    pub fn ready_count(&self) -> usize {
        self.statuses
            .iter()
            .filter(|(_, status)| status.ready())
            .count()
    }

    fn set_status(&mut self, client: Client, status: ClientStatus) {
        if let Some((_, slot)) = self.statuses.iter_mut().find(|(who, _)| *who == client) {
            *slot = status;
        } else {
            self.statuses.push((client, status));
        }
    }

    /// Connect one agent (registers MCP + installs `cutlass-editor` skill).
    pub fn connect(&mut self, client: Client) {
        let result = install(client);
        let mut status = inspect(client);
        if let Err(error) = result {
            status.error = Some(error);
        }
        self.set_status(client, status);
    }

    /// Connect every supported agent in one click.
    pub fn connect_all(&mut self) {
        for client in Client::ALL {
            self.connect(client);
        }
    }

    /// Remove Cutlass's MCP entry and skill file from one agent.
    pub fn disconnect(&mut self, client: Client) {
        let result = uninstall(client);
        let mut status = inspect(client);
        if let Err(error) = result {
            status.error = Some(error);
        }
        self.set_status(client, status);
    }
}

/// Inspect whether `client` currently has the MCP entry and skill installed.
#[must_use]
pub fn inspect(client: Client) -> ClientStatus {
    let Ok(home) = std::env::home_dir().ok_or(()) else {
        return ClientStatus::default();
    };
    inspect_in(&home, client)
}

/// Whether `client` already has a `cutlass` MCP server entry in its config.
#[must_use]
pub fn installed(client: Client) -> bool {
    inspect(client).mcp
}

/// Register this binary as a stdio MCP server and install `cutlass-editor`
/// skill in `client`.
pub fn install(client: Client) -> Result<(), String> {
    let program = std::env::current_exe()
        .map_err(|error| format!("Cannot find this Cutlass binary: {error}"))?;
    let home = std::env::home_dir().ok_or_else(|| "Cannot find the home folder".to_owned())?;
    install_in(&home, client, &program, true)
}

/// Remove Cutlass's MCP entry and `cutlass-editor` skill from `client`.
pub fn uninstall(client: Client) -> Result<(), String> {
    let home = std::env::home_dir().ok_or_else(|| "Cannot find the home folder".to_owned())?;
    uninstall_in(&home, client, true)
}

fn inspect_in(home: &Path, client: Client) -> ClientStatus {
    let mcp = has_mcp_in(home, client);
    let skill = skill_file(home, client).is_file();
    ClientStatus {
        mcp,
        skill,
        error: None,
    }
}

fn has_mcp_in(home: &Path, client: Client) -> bool {
    match client {
        Client::Antigravity => read_if_exists(&home.join(".gemini/config/mcp_config.json"))
            .is_some_and(|text| has_json_mcp_server(&text, SERVER)),
        Client::Claude => [
            home.join(".claude.json"),
            home.join(".claude/settings.json"),
        ]
        .iter()
        .any(|path| read_if_exists(path).is_some_and(|text| has_json_mcp_server(&text, SERVER))),
        Client::OpenCode => read_if_exists(&home.join(".config/opencode/opencode.json"))
            .is_some_and(|text| has_opencode_server(&text, SERVER)),
        Client::Codex => read_if_exists(&home.join(".codex/config.toml"))
            .is_some_and(|text| has_toml_server(&text, SERVER)),
    }
}

fn install_in(home: &Path, client: Client, program: &Path, use_cli: bool) -> Result<(), String> {
    match client {
        Client::Antigravity => {
            let primary = home.join(".gemini/config/mcp_config.json");
            write_json_server_file(&primary, program, add_server_to_mcp_json)?;
            // Antigravity IDE also keeps a separate file on some installs; keep
            // it synchronized when it already exists.
            let mirror = home.join(".gemini/antigravity/mcp_config.json");
            if mirror.is_file() {
                write_json_server_file(&mirror, program, add_server_to_mcp_json)?;
            }
        }
        Client::Claude => {
            let cli_ok = use_cli
                && try_cli_add(
                    client,
                    &[
                        "mcp",
                        "add",
                        "--scope",
                        "user",
                        "--transport",
                        "stdio",
                        SERVER,
                        "--",
                    ],
                    program,
                );
            if !cli_ok {
                let path = home.join(".claude.json");
                write_json_server_file(&path, program, add_server_to_mcp_json)?;
            }
        }
        Client::OpenCode => {
            let path = home.join(".config/opencode/opencode.json");
            write_json_server_file(&path, program, add_server_to_opencode_json)?;
        }
        Client::Codex => {
            let cli_ok = use_cli && try_cli_add(client, &["mcp", "add", SERVER, "--"], program);
            if !cli_ok {
                let path = home.join(".codex/config.toml");
                write_toml_server_file(&path, program)?;
            }
        }
    }
    write_skill_file(home, client)?;
    Ok(())
}

fn uninstall_in(home: &Path, client: Client, use_cli: bool) -> Result<(), String> {
    match client {
        Client::Antigravity => {
            for rel in [
                ".gemini/config/mcp_config.json",
                ".gemini/antigravity/mcp_config.json",
            ] {
                let path = home.join(rel);
                if path.is_file() {
                    remove_json_server_file(&path, remove_server_from_mcp_json)?;
                }
            }
        }
        Client::Claude => {
            if use_cli {
                let _ = try_cli_remove(client, &["mcp", "remove", "--scope", "user", SERVER]);
            }
            for rel in [".claude.json", ".claude/settings.json"] {
                let path = home.join(rel);
                if path.is_file() {
                    remove_json_server_file(&path, remove_server_from_mcp_json)?;
                }
            }
        }
        Client::OpenCode => {
            let path = home.join(".config/opencode/opencode.json");
            if path.is_file() {
                remove_json_server_file(&path, remove_server_from_opencode_json)?;
            }
        }
        Client::Codex => {
            if use_cli {
                let _ = try_cli_remove(client, &["mcp", "remove", SERVER]);
            }
            let path = home.join(".codex/config.toml");
            if path.is_file() {
                remove_toml_server_file(&path)?;
            }
        }
    }
    remove_skill_file(home, client)?;
    Ok(())
}

fn try_cli_add(client: Client, head: &[&str], program: &Path) -> bool {
    let Some(cmd) = client.cli() else {
        return false;
    };
    let Ok(output) = Command::new(cmd)
        .args(head)
        .arg(program)
        .arg("mcp")
        .output()
    else {
        return false;
    };
    output.status.success()
}

fn try_cli_remove(client: Client, args: &[&str]) -> bool {
    let Some(cmd) = client.cli() else {
        return false;
    };
    Command::new(cmd)
        .args(args)
        .output()
        .is_ok_and(|output| output.status.success())
}

fn skill_file(home: &Path, client: Client) -> PathBuf {
    let root = match client {
        Client::Antigravity => ".gemini/config/skills",
        Client::Claude => ".claude/skills",
        Client::OpenCode => ".config/opencode/skills",
        Client::Codex => ".codex/skills",
    };
    home.join(root).join(SKILL_DIR).join("SKILL.md")
}

fn write_skill_file(home: &Path, client: Client) -> Result<(), String> {
    let path = skill_file(home, client);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("Cannot create {}: {error}", parent.display()))?;
    }
    std::fs::write(&path, CUTLASS_SKILL_MD)
        .map_err(|error| format!("Cannot write {}: {error}", path.display()))?;
    Ok(())
}

fn remove_skill_file(home: &Path, client: Client) -> Result<(), String> {
    let path = skill_file(home, client);
    if path.is_file() {
        std::fs::remove_file(&path)
            .map_err(|error| format!("Cannot remove {}: {error}", path.display()))?;
    }
    if let Some(dir) = path.parent() {
        // Only removes the directory when empty.
        let _ = std::fs::remove_dir(dir);
    }
    Ok(())
}

fn read_if_exists(path: &Path) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

fn write_json_server_file(
    path: &Path,
    program: &Path,
    transform: fn(&str, &Path) -> Result<String, String>,
) -> Result<(), String> {
    let existing = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => "{}".to_owned(),
        Err(error) => return Err(format!("Cannot read {}: {error}", path.display())),
    };
    let text =
        transform(&existing, program).map_err(|error| format!("{}: {error}", path.display()))?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("Cannot create {}: {error}", parent.display()))?;
    }
    std::fs::write(path, text).map_err(|error| format!("Cannot write {}: {error}", path.display()))
}

fn remove_json_server_file(
    path: &Path,
    transform: fn(&str) -> Result<Option<String>, String>,
) -> Result<(), String> {
    let existing = std::fs::read_to_string(path)
        .map_err(|error| format!("Cannot read {}: {error}", path.display()))?;
    let Some(updated) =
        transform(&existing).map_err(|error| format!("{}: {error}", path.display()))?
    else {
        return Ok(());
    };
    std::fs::write(path, updated)
        .map_err(|error| format!("Cannot write {}: {error}", path.display()))
}

/// Add or update `mcpServers.cutlass` in standard MCP JSON (`Antigravity`,
/// `Claude Code`), preserving every other key and server.
fn add_server_to_mcp_json(text: &str, program: &Path) -> Result<String, String> {
    let mut root: Value = serde_json::from_str(text)
        .map_err(|error| format!("this is not JSON and was left alone: {error}"))?;
    {
        let object = root
            .as_object_mut()
            .ok_or_else(|| "this is not a server map and was left alone".to_owned())?;
        let servers = object
            .entry("mcpServers")
            .or_insert_with(|| Value::Object(Map::new()));
        let servers = servers
            .as_object_mut()
            .ok_or_else(|| "`mcpServers` is not an object and was left alone".to_owned())?;
        servers.insert(
            SERVER.to_owned(),
            serde_json::json!({
                "command": program.to_string_lossy(),
                "args": ["mcp"]
            }),
        );
    }
    format_json(&root)
}

fn remove_server_from_mcp_json(text: &str) -> Result<Option<String>, String> {
    let mut root: Value = serde_json::from_str(text)
        .map_err(|error| format!("this is not JSON and was left alone: {error}"))?;
    let Some(servers) = root
        .as_object_mut()
        .and_then(|object| object.get_mut("mcpServers"))
        .and_then(Value::as_object_mut)
    else {
        return Ok(None);
    };
    if servers.remove(SERVER).is_none() {
        return Ok(None);
    }
    format_json(&root).map(Some)
}

/// Add or update `mcp.servers.cutlass` in OpenCode's `opencode.json` (v2
/// schema), keeping `$schema`, `provider`/`providers`, and all other servers.
fn add_server_to_opencode_json(text: &str, program: &Path) -> Result<String, String> {
    let mut root: Value = serde_json::from_str(text)
        .map_err(|error| format!("this is not JSON and was left alone: {error}"))?;
    {
        let object = root
            .as_object_mut()
            .ok_or_else(|| "this is not a config object and was left alone".to_owned())?;
        object
            .entry("$schema")
            .or_insert_with(|| Value::String("https://opencode.ai/config.json".to_owned()));
        let mcp = object
            .entry("mcp")
            .or_insert_with(|| Value::Object(Map::new()));
        let mcp = mcp
            .as_object_mut()
            .ok_or_else(|| "`mcp` is not an object and was left alone".to_owned())?;
        let servers = mcp
            .entry("servers")
            .or_insert_with(|| Value::Object(Map::new()));
        let servers = servers
            .as_object_mut()
            .ok_or_else(|| "`mcp.servers` is not an object and was left alone".to_owned())?;
        servers.insert(
            SERVER.to_owned(),
            serde_json::json!({
                "type": "local",
                "command": [program.to_string_lossy(), "mcp"]
            }),
        );
    }
    format_json(&root)
}

fn remove_server_from_opencode_json(text: &str) -> Result<Option<String>, String> {
    let mut root: Value = serde_json::from_str(text)
        .map_err(|error| format!("this is not JSON and was left alone: {error}"))?;
    let mut changed = false;
    if let Some(mcp) = root
        .as_object_mut()
        .and_then(|object| object.get_mut("mcp"))
        .and_then(Value::as_object_mut)
    {
        if let Some(servers) = mcp.get_mut("servers").and_then(Value::as_object_mut)
            && servers.remove(SERVER).is_some()
        {
            changed = true;
        }
        // Clean up legacy v1 `mcp.cutlass` if present too.
        if mcp.remove(SERVER).is_some() {
            changed = true;
        }
    }
    if !changed {
        return Ok(None);
    }
    format_json(&root).map(Some)
}

fn format_json(value: &Value) -> Result<String, String> {
    let mut text = serde_json::to_string_pretty(value)
        .map_err(|error| format!("cannot write the config: {error}"))?;
    text.push('\n');
    Ok(text)
}

fn has_json_mcp_server(text: &str, name: &str) -> bool {
    let Ok(Value::Object(root)) = serde_json::from_str::<Value>(text) else {
        return false;
    };
    root.get("mcpServers")
        .and_then(Value::as_object)
        .is_some_and(|servers| servers.contains_key(name))
}

/// Checks both OpenCode v2 (`mcp.servers.<name>`) and legacy v1 (`mcp.<name>`).
fn has_opencode_server(text: &str, name: &str) -> bool {
    let Ok(Value::Object(root)) = serde_json::from_str::<Value>(text) else {
        return false;
    };
    let Some(mcp) = root.get("mcp").and_then(Value::as_object) else {
        return false;
    };
    if mcp
        .get("servers")
        .and_then(Value::as_object)
        .is_some_and(|servers| servers.contains_key(name))
    {
        return true;
    }
    mcp.contains_key(name)
}

fn is_toml_server_header(line: &str, name: &str) -> bool {
    let trimmed = line.trim();
    let plain = format!("[mcp_servers.{name}]");
    let quoted = format!("[mcp_servers.\"{name}\"]");
    trimmed == plain || trimmed == quoted
}

fn has_toml_server(text: &str, name: &str) -> bool {
    text.lines().any(|line| is_toml_server_header(line, name))
}

fn escape_toml_string(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out
}

fn toml_server_block(program: &Path) -> String {
    let escaped = escape_toml_string(&program.to_string_lossy());
    format!("[mcp_servers.{SERVER}]\ncommand = \"{escaped}\"\nargs = [\"mcp\"]\n")
}

/// Remove `[mcp_servers.cutlass]` (and its subtables like `.env`) while
/// preserving every other section verbatim.
fn remove_toml_server_section(text: &str, name: &str) -> (String, bool) {
    let sub_plain = format!("[mcp_servers.{name}.");
    let sub_quoted = format!("[mcp_servers.\"{name}\".");
    let mut out = String::with_capacity(text.len());
    let mut skipping = false;
    let mut removed = false;
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            let matches = is_toml_server_header(trimmed, name)
                || trimmed.starts_with(&sub_plain)
                || trimmed.starts_with(&sub_quoted);
            if matches {
                skipping = true;
                removed = true;
                continue;
            }
            skipping = false;
        }
        if !skipping {
            out.push_str(line);
        }
    }
    (out, removed)
}

fn upsert_toml_server(text: &str, program: &Path) -> String {
    let (mut cleaned, _) = remove_toml_server_section(text, SERVER);
    if !cleaned.is_empty() && !cleaned.ends_with('\n') {
        cleaned.push('\n');
    }
    if !cleaned.is_empty() && !cleaned.ends_with("\n\n") {
        cleaned.push('\n');
    }
    cleaned.push_str(&toml_server_block(program));
    cleaned
}

fn write_toml_server_file(path: &Path, program: &Path) -> Result<(), String> {
    let existing = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => String::new(),
        Err(error) => return Err(format!("Cannot read {}: {error}", path.display())),
    };
    let updated = upsert_toml_server(&existing, program);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("Cannot create {}: {error}", parent.display()))?;
    }
    std::fs::write(path, updated)
        .map_err(|error| format!("Cannot write {}: {error}", path.display()))
}

fn remove_toml_server_file(path: &Path) -> Result<(), String> {
    let existing = std::fs::read_to_string(path)
        .map_err(|error| format!("Cannot read {}: {error}", path.display()))?;
    let (updated, removed) = remove_toml_server_section(&existing, SERVER);
    if !removed {
        return Ok(());
    }
    std::fs::write(path, updated)
        .map_err(|error| format!("Cannot write {}: {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};

    use serde_json::{Map, Value};

    use super::{
        CUTLASS_SKILL_MD, Client, SERVER, add_server_to_mcp_json, add_server_to_opencode_json,
        has_json_mcp_server, has_opencode_server, has_toml_server, inspect_in, install_in,
        remove_server_from_mcp_json, remove_server_from_opencode_json, remove_toml_server_section,
        uninstall_in, upsert_toml_server,
    };

    fn temp_home(tag: &str) -> PathBuf {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "cutlass-mcp-install-{tag}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(&dir);
        dir
    }

    #[test]
    fn bundled_skill_md_parses_in_cutlass_agent() {
        let parsed = cutlass_agent::parse_skill_md(CUTLASS_SKILL_MD);
        assert!(parsed.is_ok(), "skill failed to parse: {parsed:?}");
        if let Ok(skill) = parsed {
            assert_eq!(skill.title, "cutlass-editor");
            assert!(!skill.description.is_empty());
            assert!(!skill.body.is_empty());
            assert!(!skill.allowed_tools.is_empty());
        }
    }

    #[test]
    fn adding_cutlass_keeps_the_other_mcp_json_servers() {
        let before = r#"{
  "mcpServers": {
    "filesystem": { "command": "npx", "args": ["server-filesystem"] }
  },
  "theme": "dark"
}"#;
        let after = add_server_to_mcp_json(before, Path::new("/home/me/bin/cutlass"));
        assert!(after.is_ok());
        let after = after.unwrap_or_default();
        let value: Value = serde_json::from_str(&after).unwrap_or(Value::Null);
        assert_eq!(value["theme"], "dark");
        assert!(has_json_mcp_server(&after, "filesystem"));
        assert!(has_json_mcp_server(&after, SERVER));
        assert_eq!(
            value["mcpServers"][SERVER]["command"],
            "/home/me/bin/cutlass"
        );
        assert_eq!(value["mcpServers"][SERVER]["args"][0], "mcp");
        let removed = remove_server_from_mcp_json(&after)
            .ok()
            .flatten()
            .unwrap_or_default();
        assert!(!has_json_mcp_server(&removed, SERVER));
        assert!(has_json_mcp_server(&removed, "filesystem"));
    }

    #[test]
    fn opencode_json_preserves_schema_providers_and_other_servers() {
        let before = r#"{
  "$schema": "https://opencode.ai/config.json",
  "provider": { "local": {} },
  "mcp": {
    "servers": {
      "other": { "type": "local", "command": ["npx", "other"] }
    }
  }
}"#;
        let after = add_server_to_opencode_json(before, Path::new("/opt/cutlass"));
        assert!(after.is_ok());
        let after = after.unwrap_or_default();
        let value: Value = serde_json::from_str(&after).unwrap_or(Value::Null);
        assert_eq!(value["$schema"], "https://opencode.ai/config.json");
        assert!(value.get("provider").is_some());
        assert!(has_opencode_server(&after, "other"));
        assert!(has_opencode_server(&after, SERVER));
        assert_eq!(value["mcp"]["servers"][SERVER]["type"], "local");
        assert_eq!(
            value["mcp"]["servers"][SERVER]["command"],
            serde_json::json!(["/opt/cutlass", "mcp"])
        );
        let removed = remove_server_from_opencode_json(&after)
            .ok()
            .flatten()
            .unwrap_or_default();
        assert!(!has_opencode_server(&removed, SERVER));
        assert!(has_opencode_server(&removed, "other"));
    }

    #[test]
    fn opencode_detects_legacy_v1_entries_and_removes_them() {
        let legacy = r#"{"mcp":{"cutlass":{"type":"local","command":["cutlass","mcp"]}}}"#;
        assert!(has_opencode_server(legacy, SERVER));
        let cleaned = remove_server_from_opencode_json(legacy)
            .ok()
            .flatten()
            .unwrap_or_default();
        assert!(!has_opencode_server(&cleaned, SERVER));
    }

    #[test]
    fn adding_cutlass_twice_does_not_duplicate_it() {
        let once = add_server_to_mcp_json("{}", Path::new("/opt/cutlass")).unwrap_or_default();
        let twice = add_server_to_mcp_json(&once, Path::new("/opt/cutlass")).unwrap_or_default();
        let value: Value = serde_json::from_str(&twice).unwrap_or(Value::Null);
        assert_eq!(value["mcpServers"].as_object().map_or(0, Map::len), 1);
    }

    #[test]
    fn a_config_that_is_not_a_map_is_left_alone() {
        assert!(add_server_to_mcp_json("[1, 2]", Path::new("/opt/cutlass")).is_err());
        assert!(add_server_to_mcp_json(r#"{"mcpServers": 4}"#, Path::new("/opt/cutlass")).is_err());
        assert!(add_server_to_mcp_json("{oops", Path::new("/opt/cutlass")).is_err());
        assert!(add_server_to_opencode_json(r#"{"mcp": 4}"#, Path::new("/opt/cutlass")).is_err());
        assert!(
            add_server_to_opencode_json(r#"{"mcp": {"servers": []}}"#, Path::new("/opt/cutlass"))
                .is_err()
        );
    }

    #[test]
    fn codex_toml_upsert_and_remove_preserve_other_sections() {
        let before = "[mcp_servers.node_repl]\ncommand = \"node_repl\"\n\n[mcp_servers.cutlass]\ncommand = \"/old/cutlass\"\nargs = [\"mcp\"]\n\n[mcp_servers.cutlass.env]\nFOO = \"1\"\n\n[mcp_servers.motion]\ntype = \"http\"\nurl = \"https://mcp.motion.dev\"\n";
        let updated = upsert_toml_server(before, Path::new("C:\\Apps\\cutlass.exe"));
        assert!(has_toml_server(&updated, "node_repl"));
        assert!(has_toml_server(&updated, "motion"));
        assert!(has_toml_server(&updated, SERVER));
        assert!(!updated.contains("/old/cutlass"));
        assert!(updated.contains("command = \"C:\\\\Apps\\\\cutlass.exe\""));
        assert_eq!(updated.matches("[mcp_servers.cutlass]").count(), 1);
        let (removed, did_remove) = remove_toml_server_section(&updated, SERVER);
        assert!(did_remove);
        assert!(!has_toml_server(&removed, SERVER));
        assert!(has_toml_server(&removed, "node_repl"));
        assert!(has_toml_server(&removed, "motion"));
    }

    #[test]
    fn install_and_uninstall_round_trip_for_all_four_clients() {
        let home = temp_home("all-clients");
        let mirror = home.join(".gemini/antigravity/mcp_config.json");
        assert!(
            std::fs::create_dir_all(mirror.parent().unwrap_or(&home)).is_ok()
                && std::fs::write(&mirror, "{}").is_ok()
        );
        let program = Path::new("/opt/cutlass/bin/cutlass");
        for client in Client::ALL {
            assert!(!inspect_in(&home, client).any_installed());
            let installed = install_in(&home, client, program, false);
            assert!(installed.is_ok(), "{client:?}: {installed:?}");
            let status = inspect_in(&home, client);
            assert!(status.mcp, "{client:?} mcp missing");
            assert!(status.skill, "{client:?} skill missing");
            assert!(status.ready(), "{client:?} not ready");
        }
        // Antigravity mirror stays in sync when it already existed.
        let mirror_text = std::fs::read_to_string(&mirror).unwrap_or_default();
        assert!(has_json_mcp_server(&mirror_text, SERVER));

        for client in Client::ALL {
            let removed = uninstall_in(&home, client, false);
            assert!(removed.is_ok(), "{client:?}: {removed:?}");
            let status = inspect_in(&home, client);
            assert!(!status.mcp, "{client:?} mcp still present");
            assert!(!status.skill, "{client:?} skill still present");
        }
        let mirror_after = std::fs::read_to_string(&mirror).unwrap_or_default();
        assert!(!has_json_mcp_server(&mirror_after, SERVER));
        let _ = std::fs::remove_dir_all(&home);
    }
}
