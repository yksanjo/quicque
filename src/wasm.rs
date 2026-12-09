//! Browser build: the same server code, run inside the page with demo data held in memory.
//! Nothing is saved. A reload resets everything.

use std::sync::atomic::AtomicU64;
use std::sync::Mutex;

use crate::store::Store;

pub static NOW: AtomicU64 = AtomicU64::new(0);
static STORE: Mutex<Option<Store>> = Mutex::new(None);
static OUT: Mutex<Vec<u8>> = Mutex::new(Vec::new());

#[unsafe(no_mangle)]
pub extern "C" fn qq_set_now(secs: u64) {
    NOW.store(secs, std::sync::atomic::Ordering::Relaxed);
}

#[unsafe(no_mangle)]
pub extern "C" fn qq_alloc(len: usize) -> *mut u8 {
    let mut v = Vec::<u8>::with_capacity(len);
    let p = v.as_mut_ptr();
    std::mem::forget(v);
    p
}

/// Handle one JSON-RPC line. Returns the reply length; read it with `qq_out_ptr`. 0 = no reply.
#[unsafe(no_mangle)]
pub extern "C" fn qq_handle(ptr: *mut u8, len: usize) -> usize {
    let bytes = unsafe { Vec::from_raw_parts(ptr, len, len) };
    let line = String::from_utf8_lossy(&bytes).to_string();
    let mut guard = STORE.lock().unwrap();
    let store = guard.get_or_insert_with(Store::in_memory);
    let reply = crate::protocol::handle_line(&line, store).unwrap_or_default();
    let mut out = OUT.lock().unwrap();
    *out = reply.into_bytes();
    out.len()
}

#[unsafe(no_mangle)]
pub extern "C" fn qq_out_ptr() -> *const u8 {
    OUT.lock().unwrap().as_ptr()
}
