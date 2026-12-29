// pattern: Functional Core (module root)
//! Agent Client Protocol (ACP) bridge.
//!
//! PawChan can use a coding agent that is already installed on this machine
//! (Claude Code, Codex, OpenCode or any other ACP agent) as the companion's
//! conversation brain. The agent keeps its own sign-in and model settings:
//! PawChan never reads its credentials and never installs an adapter.
//!
//! The agent is used for conversation only. No file-system or terminal
//! capability is offered, permission requests are always declined, and a turn
//! that still tries to change something is cancelled.
pub mod agents;
mod client;
pub mod protocol;
pub mod provider;

pub use agents::{detect_agents, AcpAgentInfo, AcpAgentKind, AcpLaunch};
pub use provider::AcpProvider;

/// Tells `pawchan-hook` to stay silent inside agents that PawChan itself
/// started, so the companion does not react to its own conversation.
pub const HOOK_DISABLED_ENV: &str = "PAWCHAN_HOOK_DISABLED";
