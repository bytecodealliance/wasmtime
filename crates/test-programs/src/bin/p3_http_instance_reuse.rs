mod bindings {
    wit_bindgen::generate!({
        path: "../wasi-http/src/p3/wit",
        world: "wasi:http/service",
        generate_all,
    });
}

use {
    bindings::{
        exports::wasi::http::handler::Guest as Handler,
        wasi::http::types::{ErrorCode, Fields, Request, Response},
        wit_future, wit_stream,
    },
    std::{
        sync::atomic::{AtomicU32, Ordering::Relaxed},
        thread,
    },
};

static REQUESTS: AtomicU32 = AtomicU32::new(0);

struct Service;
bindings::export!(Service with_types_in bindings);

impl Handler for Service {
    async fn handle(_: Request) -> Result<Response, ErrorCode> {
        let number = REQUESTS.fetch_add(1, Relaxed) + 1;
        let (mut tx, rx) = wit_stream::new();

        wit_bindgen::spawn_local(async move {
            tx.write_all(format!("request {number}\n").into_bytes())
                .await;
            // Queue a thread, then exit the task before it runs.
            thread::spawn(move || {
                wit_bindgen::block_on(async move {
                    tx.write_all(format!("thread {number}\n").into_bytes())
                        .await;
                });
            });
        });

        Ok(Response::new(Fields::new(), Some(rx), wit_future::new(|| Ok(None)).1).0)
    }
}

// Unused function; required since this file is built as a `bin`:
fn main() {}
