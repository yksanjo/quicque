//! QuicQue — an open music-licensing layer for independent film, served over MCP.
//!
//! Design goals:
//! - Tiny: stores only an index (composers, track metadata, prices, licence requests).
//!   Audio never touches QuicQue — tracks point at the composer's own links.
//! - Plug-in: speaks the Model Context Protocol over stdio, so any AI assistant
//!   (Claude, ChatGPT, Cursor, ...) can use it with no extra app.
//! - Fair: free to search, a small platform fee only when a licence is paid.

mod licence;
mod matching;
mod protocol;
mod store;
mod tools;

use std::io::{self, BufRead, Write};

fn main() {
    let data_path = std::env::var("QUICQUE_DATA").unwrap_or_else(|_| "quicque-data.json".into());
    let mut store = store::Store::load_or_seed(&data_path);

    let stdin = io::stdin();
    let mut stdout = io::stdout();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        if let Some(reply) = protocol::handle_line(&line, &mut store) {
            let _ = writeln!(stdout, "{reply}");
            let _ = stdout.flush();
        }
    }
}
