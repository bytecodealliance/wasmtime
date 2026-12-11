mod bindings {
    wit_bindgen::generate!({
        path: "../wasi-http/src/p3/wit",
        inline: r#"
            package my:bindings;

            world my-world {
                import wasi:http/handler@0.3.3;
            }
        "#,
        with: {
            "wasi:http/handler@0.3.3": generate,
            "wasi:http/types@0.3.3": wasip3::http::types,
            "wasi:clocks/types@0.3.3": wasip3::clocks::types,
        },
    });
}

use bindings::wasi::http::handler;
use std::time::Duration;
use wasip3::clocks::monotonic_clock;
use wasip3::http::types::{ErrorCode, Request, Response};

struct Component;

wasip3::http::service::export!(Component);

impl wasip3::exports::http::handler::Guest for Component {
    async fn handle(request: Request) -> Result<Response, ErrorCode> {
        // First, sleep briefly.  This will ensure the next call happens via a
        // host->guest call to the `wit_bindgen_rt::async_support::callback`
        // function, which exercises different code paths in both the host and
        // the guest, which we want to test here.
        let duration = Duration::from_millis(10);
        monotonic_clock::wait_for(duration.as_nanos().try_into().unwrap()).await;

        handler::handle(request).await
    }
}

// Unused function; required since this file is built as a `bin`:
fn main() {}
