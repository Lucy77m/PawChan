// pattern: Imperative Shell
//! Local multi-harness bridge: loopback HTTP/WS server, approval broker, and
//! shared Pet Protocol v1 types.
pub mod antigravity;
pub mod approval;
pub mod claude_code;
pub mod companion;
pub mod events;
pub mod installer;
pub mod mood;
pub mod persona;
pub(crate) mod presence;
pub mod protocol;
pub mod quota;
pub mod runtime;
pub mod server;
pub mod state;

pub use server::{HarnessBridge, HarnessEventSink};
pub(crate) use server::{start, TauriHarnessSink};

#[cfg(test)]
mod tests;
