//! VansonCraft's MCP server.
//!
//! [Model Context Protocol](https://modelcontextprotocol.io) over stdio: newline-delimited
//! JSON-RPC 2.0, hand-written (no async runtime). The server exposes VansonCraft as a set of MCP
//! tools and resources and forwards everything to a [`Backend`]:
//!
//! - [`Remote`] talks to a running desktop app through its loopback JSON-lines control channel
//!   (`vansoncraft --control 7979`): one `{"id","method","params"}` line in, one
//!   `{"id","ok","result"|"error"}` line out.
//! - [`Headless`] hosts an in-process [`vansoncraft_engine::Session`] and implements the same
//!   control-channel method names itself (rendering screenshots with `vansoncraft-render`), so agents
//!   can draw and look at the result without a window.
//!
//! Entry points: [`Server::serve`] (stdio loop) and [`Server::handle_line`] (one message).
#![forbid(unsafe_code)]

mod backend;
mod find;
mod headless;
mod howto;
mod intake;
mod launch;
pub mod logging;
mod prompts;
mod resources;
mod server;
mod tools;
mod ui_catalog;

pub use backend::{Backend, ConnectError, ConnectErrorKind, Remote, agent_defaults};
pub use headless::Headless;
pub use launch::{Launch, Launched, Launching};
pub use prompts::{PROMPTS, PromptArg, PromptDef};
pub use resources::{DOC_JSON_URI, DOC_URI, TEMPLATES};
pub use server::{PROTOCOL_VERSION, Server};
pub use tools::{ToolResult, call_tool, tool_definitions};

/// Default control-channel address of the desktop app.
pub const DEFAULT_ADDR: &str = "127.0.0.1:7979";

#[cfg(test)]
mod tests;
