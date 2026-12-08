cfg_select! {
    not(has_native_signals) => {
        // If signals-based traps are disabled statically then there's no
        // platform signal handler and no per-thread init, so stub these both
        // out.
        pub enum SignalHandler {}

        #[inline]
        pub fn lazy_per_thread_init() -> bool {
            true
        }
    }
    target_vendor = "apple" => {
        // On macOS a dynamic decision is made to use mach ports or signals at
        // process initialization time.

        use core::sync::atomic::{AtomicU8, Ordering};

        /// Installed trap mechanism, or `UNINIT` if no `TrapHandler` exists
        /// yet, in which case per-thread init must be retried later.
        static MECHANISM: AtomicU8 = AtomicU8::new(MECHANISM_UNINIT);
        const MECHANISM_UNINIT: u8 = 0;
        const MECHANISM_SIGNALS: u8 = 1;
        const MECHANISM_MACH_PORTS: u8 = 2;

        pub use super::signals::SignalHandler;

        pub enum TrapHandler {
            Signals(super::signals::TrapHandler),
            #[allow(dead_code, reason = "used for its drop")]
            MachPorts(super::machports::TrapHandler),
        }

        impl TrapHandler {
            pub unsafe fn new(macos_use_mach_ports: bool) -> TrapHandler {
                // Publish only after the handler (e.g. `WASMTIME_PORT`) is set up.
                let (handler, mechanism) = unsafe {
                    if macos_use_mach_ports {
                        (
                            TrapHandler::MachPorts(super::machports::TrapHandler::new()),
                            MECHANISM_MACH_PORTS,
                        )
                    } else {
                        (
                            TrapHandler::Signals(super::signals::TrapHandler::new(false)),
                            MECHANISM_SIGNALS,
                        )
                    }
                };
                MECHANISM.store(mechanism, Ordering::Relaxed);
                handler
            }

            pub fn validate_config(&self, macos_use_mach_ports: bool) {
                match self {
                    TrapHandler::Signals(t) => t.validate_config(macos_use_mach_ports),
                    TrapHandler::MachPorts(_) => assert!(macos_use_mach_ports),
                }
            }
        }

        /// Returns `false` if initialization can't complete yet  and should be
        /// retried - will be called repeatedly until it returns `true`. This behavior
        /// is required because an Engine might need signals or mach ports
        /// configured for trap handling on this thread (depending on Config), after a
        /// prior Engine used signal_based_trap(false).
        pub fn lazy_per_thread_init() -> bool {
            match MECHANISM.load(Ordering::Acquire) {
                MECHANISM_MACH_PORTS => {
                    super::machports::lazy_per_thread_init();
                    true
                }
                MECHANISM_SIGNALS => {
                    super::signals::lazy_per_thread_init();
                    true
                }
                // signal_based_trap(false) case:
                _ => false,
            }
        }
    }
    _ => {
        // Otherwise unix platforms use the signals-based implementation of
        // these functions.
        pub use super::signals::{TrapHandler, SignalHandler};

        pub fn lazy_per_thread_init() -> bool {
            super::signals::lazy_per_thread_init();
            true
        }
    }
}
