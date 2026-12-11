//! `between-bytes-timeout` bounds the wait for each chunk of the body: the server
//! sends one chunk then stalls, so reading the second one must fail.
use std::time::Duration;

use wasip3::http::types::{ErrorCode, Method, Scheme};

struct Component;

wasip3::cli::command::export!(Component);

impl wasip3::exports::cli::run::Guest for Component {
    async fn run() -> Result<(), ()> {
        let addr = wasip3::cli::environment::get_environment()
            .into_iter()
            .find_map(|(k, v)| k.eq("HTTP_SERVER").then_some(v))
            .unwrap();
        let between_bytes = Duration::from_millis(100).as_nanos() as u64;

        let res = test_programs::p3::http::request(
            Method::Get,
            Scheme::Http,
            &addr,
            "/between-bytes-timeout",
            None,
            None,
            None,                // connect_timeout
            None,                // first_byte_timeout
            Some(between_bytes), // between_bytes_timeout
        )
        .await;

        let err = match res {
            Ok(_) => panic!("the stalled second chunk should have timed out"),
            Err(err) => err,
        };
        assert!(
            matches!(
                err.downcast_ref::<ErrorCode>(),
                Some(ErrorCode::ConnectionReadTimeout)
            ),
            "expected a connection read timeout: {err:?}"
        );
        Ok(())
    }
}

fn main() {}
