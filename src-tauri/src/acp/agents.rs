// pattern: Mixed (pure launch description + executable lookup)
//! Which ACP agents PawChan knows, and how to start them.
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::ffi::OsString;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AcpAgentKind {
    Claude,
    Codex,
    OpenCode,
    Custom,
}

impl AcpAgentKind {
    pub const KNOWN: [Self; 3] = [Self::Claude, Self::Codex, Self::OpenCode];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Codex => "codex",
            Self::OpenCode => "opencode",
            Self::Custom => "custom",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "claude" => Some(Self::Claude),
            "codex" => Some(Self::Codex),
            "opencode" => Some(Self::OpenCode),
            "custom" => Some(Self::Custom),
            _ => None,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Claude => "Claude Code",
            Self::Codex => "Codex",
            Self::OpenCode => "OpenCode",
            Self::Custom => "Custom agent",
        }
    }

    fn default_command(self) -> &'static str {
        match self {
            Self::Claude => "claude-agent-acp",
            Self::Codex => "codex-acp",
            Self::OpenCode => "opencode",
            Self::Custom => "",
        }
    }

    fn default_args(self) -> &'static [&'static str] {
        match self {
            Self::OpenCode => &["acp"],
            _ => &[],
        }
    }

    /// The command line tool that the user already signs in with.
    fn host_command(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Codex => "codex",
            Self::OpenCode => "opencode",
            Self::Custom => "",
        }
    }

    /// Shown to the user. PawChan never runs it.
    pub fn install_command(self) -> &'static str {
        match self {
            Self::Claude => "npm install -g @agentclientprotocol/claude-agent-acp",
            Self::Codex => "npm install -g @agentclientprotocol/codex-acp",
            Self::OpenCode => "npm install -g opencode-ai",
            Self::Custom => "",
        }
    }

    pub fn sign_in_hint(self) -> &'static str {
        match self {
            Self::Claude => "Run `claude` in a terminal and sign in, then try again.",
            Self::Codex => "Run `codex login` in a terminal, then try again.",
            Self::OpenCode => "Run `opencode auth login` in a terminal, then try again.",
            Self::Custom => "Sign in with the agent's own command, then try again.",
        }
    }
}

/// How one configured provider starts its agent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AcpLaunch {
    pub agent: AcpAgentKind,
    pub command: String,
    pub args: Vec<String>,
}

impl AcpLaunch {
    pub fn known(agent: AcpAgentKind) -> Self {
        Self {
            agent,
            command: agent.default_command().to_string(),
            args: agent
                .default_args()
                .iter()
                .map(|arg| arg.to_string())
                .collect(),
        }
    }

    /// Read `acp_agent`, `acp_command` and `acp_args` from the provider config.
    pub fn from_extra(extra: &HashMap<String, Value>) -> Result<Self, String> {
        let text = |key: &str| {
            extra
                .get(key)
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
        };
        let agent = match text("acp_agent") {
            Some(value) => {
                AcpAgentKind::parse(value).ok_or_else(|| format!("unknown ACP agent '{value}'"))?
            }
            None => AcpAgentKind::Claude,
        };
        let mut launch = Self::known(agent);
        if agent == AcpAgentKind::Custom {
            launch.command = text("acp_command")
                .ok_or("enter the command that starts the custom ACP agent")?
                .to_string();
            launch.args = text("acp_args").map(split_arguments).unwrap_or_default();
        }
        Ok(launch)
    }
}

/// Split an argument line on spaces. Quotes group words; backslashes stay as
/// they are so Windows paths survive.
fn split_arguments(line: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut started = false;
    let mut quote: Option<char> = None;
    for ch in line.chars() {
        match quote {
            Some(open) if ch == open => quote = None,
            Some(_) => current.push(ch),
            None if ch == '"' || ch == '\'' => {
                quote = Some(ch);
                started = true;
            }
            None if ch.is_whitespace() => {
                if started {
                    args.push(std::mem::take(&mut current));
                    started = false;
                }
            }
            None => {
                current.push(ch);
                started = true;
            }
        }
    }
    if started {
        args.push(current);
    }
    args
}

/// Environment that keeps an agent in conversation-only mode.
pub fn child_environment(
    agent: AcpAgentKind,
    version: Option<&str>,
    inherited: impl Fn(&str) -> Option<String>,
) -> Vec<(String, String)> {
    let mut env = vec![(super::HOOK_DISABLED_ENV.to_string(), "1".to_string())];
    match agent {
        AcpAgentKind::Claude => {
            env.push(("CLAUDE_AGENT_ACP_PROTOCOL".into(), "v1".into()));
            env.push(("CLAUDE_CODE_DISABLE_AUTO_MEMORY".into(), "1".into()));
        }
        AcpAgentKind::Codex => env.push(("INITIAL_AGENT_MODE".into(), "read-only".into())),
        AcpAgentKind::OpenCode => env.push((
            "OPENCODE_CONFIG_CONTENT".into(),
            opencode_config(version, inherited("OPENCODE_CONFIG_CONTENT").as_deref()),
        )),
        AcpAgentKind::Custom => {}
    }
    env
}

/// OpenCode 2 replaced the `permission` map with an ordered rule list.
fn opencode_config(version: Option<&str>, inherited: Option<&str>) -> String {
    let mut config = inherited
        .and_then(|raw| serde_json::from_str::<Value>(raw).ok())
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({}));
    let major = version
        .and_then(|text| {
            text.split(|ch: char| !ch.is_ascii_digit())
                .find(|part| !part.is_empty())
        })
        .and_then(|part| part.parse::<u32>().ok())
        .unwrap_or(1);
    if major >= 2 {
        config["permissions"] = json!([{ "action": "*", "resource": "*", "effect": "deny" }]);
    } else {
        config["permission"] = json!({ "*": "deny" });
    }
    config.to_string()
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
pub struct AcpAgentInfo {
    pub agent: String,
    pub name: String,
    /// "available": ready to use. "adapter_missing": the agent is installed but
    /// its ACP adapter is not. "not_installed": neither was found.
    pub status: String,
    pub command: String,
    pub install_command: String,
}

/// Look for executables only. No agent is started.
pub fn detect_agents() -> Vec<AcpAgentInfo> {
    describe_agents(|command| find_executable(command).is_some())
}

fn describe_agents(installed: impl Fn(&str) -> bool) -> Vec<AcpAgentInfo> {
    AcpAgentKind::KNOWN
        .into_iter()
        .map(|agent| {
            let status = if installed(agent.default_command()) {
                "available"
            } else if installed(agent.host_command()) {
                "adapter_missing"
            } else {
                "not_installed"
            };
            AcpAgentInfo {
                agent: agent.as_str().into(),
                name: agent.display_name().into(),
                status: status.into(),
                command: agent.default_command().into(),
                install_command: agent.install_command().into(),
            }
        })
        .collect()
}

/// `PATH` plus the usual per-user install folders. A desktop app started from
/// the dock or start menu often misses what the user's shell adds.
pub fn search_path() -> OsString {
    let inherited = std::env::var_os("PATH").unwrap_or_default();
    let mut paths: Vec<PathBuf> = std::env::split_paths(&inherited).collect();
    let mut add = |path: PathBuf| {
        if !paths.contains(&path) {
            paths.push(path);
        }
    };
    #[cfg(windows)]
    if let Some(app_data) = std::env::var_os("APPDATA") {
        add(PathBuf::from(app_data).join("npm"));
    }
    if let Some(home) = dirs_next::home_dir() {
        for parts in [
            [".local", "bin"],
            [".npm-global", "bin"],
            [".bun", "bin"],
            [".opencode", "bin"],
        ] {
            add(parts
                .iter()
                .fold(home.clone(), |path, part| path.join(part)));
        }
    }
    #[cfg(unix)]
    for path in ["/usr/local/bin", "/opt/homebrew/bin"] {
        add(PathBuf::from(path));
    }
    std::env::join_paths(paths).unwrap_or(inherited)
}

/// Resolve a command to a file. On Windows this also finds `.cmd` shims, which
/// npm creates and `CreateProcess` does not look up by itself.
pub fn find_executable(command: &str) -> Option<PathBuf> {
    if command.trim().is_empty() {
        return None;
    }
    #[cfg(windows)]
    {
        which::which_in(command, Some(search_path()), std::env::temp_dir()).ok()
    }
    #[cfg(not(windows))]
    {
        use std::os::unix::fs::PermissionsExt;
        let runnable = |path: &std::path::Path| {
            path.metadata()
                .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
        };
        let direct = PathBuf::from(command);
        if direct.components().count() > 1 {
            return (direct.is_absolute() && runnable(&direct)).then_some(direct);
        }
        std::env::split_paths(&search_path())
            .map(|directory| directory.join(command))
            .find(|candidate| runnable(candidate))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn extra(entries: &[(&str, &str)]) -> HashMap<String, Value> {
        entries
            .iter()
            .map(|(key, value)| (key.to_string(), json!(value)))
            .collect()
    }

    #[test]
    fn launch_reads_known_and_custom_agents() {
        assert_eq!(
            AcpLaunch::from_extra(&HashMap::new()).unwrap(),
            AcpLaunch::known(AcpAgentKind::Claude)
        );
        let opencode = AcpLaunch::from_extra(&extra(&[
            ("acp_agent", "opencode"),
            ("acp_command", "ignored"),
        ]))
        .unwrap();
        assert_eq!(opencode.command, "opencode");
        assert_eq!(opencode.args, ["acp"]);
        let custom = AcpLaunch::from_extra(&extra(&[
            ("acp_agent", "custom"),
            ("acp_command", "gemini"),
            ("acp_args", r#"--acp "C:\My Files\x" ''"#),
        ]))
        .unwrap();
        assert_eq!(custom.args, ["--acp", r"C:\My Files\x", ""]);
        assert!(AcpLaunch::from_extra(&extra(&[("acp_agent", "custom")])).is_err());
        assert!(AcpLaunch::from_extra(&extra(&[("acp_agent", "nope")])).is_err());
    }

    #[test]
    fn child_environment_locks_agents_down() {
        let none = |_: &str| None;
        let find = |env: Vec<(String, String)>, key: &str| {
            env.into_iter()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value)
        };
        for agent in AcpAgentKind::KNOWN {
            assert_eq!(
                find(
                    child_environment(agent, None, none),
                    "PAWCHAN_HOOK_DISABLED"
                )
                .as_deref(),
                Some("1")
            );
        }
        assert_eq!(
            find(
                child_environment(AcpAgentKind::Codex, None, none),
                "INITIAL_AGENT_MODE"
            )
            .as_deref(),
            Some("read-only")
        );
        let config = |version, inherited: Option<&str>| -> Value {
            let inherited = inherited.map(str::to_string);
            let env = child_environment(AcpAgentKind::OpenCode, version, |_| inherited.clone());
            serde_json::from_str(&find(env, "OPENCODE_CONFIG_CONTENT").unwrap()).unwrap()
        };
        let v1 = config(
            Some("1.4.2"),
            Some(r#"{"model":"a/b","permission":{"bash":"allow"}}"#),
        );
        assert_eq!(v1, json!({ "model": "a/b", "permission": { "*": "deny" } }));
        let v2 = config(Some("opencode v2.0.1"), Some("not json"));
        assert_eq!(v2["permissions"][0]["effect"], "deny");
        assert!(v2.get("permission").is_none());
    }

    #[test]
    fn detection_tells_a_missing_adapter_from_a_missing_agent() {
        let agents = describe_agents(|command| matches!(command, "claude" | "opencode"));
        let status: Vec<_> = agents.iter().map(|agent| agent.status.as_str()).collect();
        assert_eq!(status, ["adapter_missing", "not_installed", "available"]);
        assert!(find_executable("pawchan-definitely-missing-agent").is_none());
        assert!(find_executable(" ").is_none());
    }
}
