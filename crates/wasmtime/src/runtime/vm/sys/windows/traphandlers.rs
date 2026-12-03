pub fn lazy_per_thread_init() -> bool {
    // unused on Windows
    true
}

cfg_select! {
    has_native_signals => {
        pub use super::vectored_exceptions::{TrapHandler, SignalHandler };
    }
    _ => {
        pub enum SignalHandler {}
    }
}
