// pattern: Imperative Shell
//! Local multi-harness bridge: loopback HTTP/WS server, approval broker, and
//! shared Pet Protocol v1 types.
pub mod approval;
pub mod claude_code;
pub mod events;
pub mod protocol;
pub mod runtime;
pub mod server;
pub mod state;

pub use server::{HarnessBridge, HarnessEventSink};
pub(crate) use server::{start, TauriHarnessSink};

#[cfg(test)]
mod tests;
