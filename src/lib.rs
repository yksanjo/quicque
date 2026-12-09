//! QuicQue library: the MCP server logic, shared by the stdio binary and the browser (WebAssembly) build.

pub mod licence;
pub mod matching;
pub mod protocol;
pub mod store;
pub mod tools;
#[cfg(target_arch = "wasm32")]
pub mod wasm;
