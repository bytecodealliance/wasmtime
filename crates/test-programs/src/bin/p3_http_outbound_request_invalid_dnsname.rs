use wasip3::http::types::{ErrorCode, Method, Scheme};

struct Component;

wasip3::cli::command::export!(Component);

impl wasip3::exports::cli::run::Guest for Component {
    async fn run() -> Result<(), ()> {
        let (transmit, _response) = test_programs::p3::http::request_with_transmit_result(
            Method::Get,
            Scheme::Http,
            "some.invalid.dnsname:3000",
            "/",
            None,
            None,
            None,
            None,
            None,
        )
        .await
        .expect("failed to construct request");

        let e = transmit.expect_err("expected request transmission to fail");
        assert!(
            matches!(
                e.downcast_ref::<ErrorCode>()
                    .expect("expected a wasi-http ErrorCode"),
                ErrorCode::DnsError(_) | ErrorCode::ConnectionRefused,
            ),
            "Unexpected error: {e:#?}"
        );
        Ok(())
    }
}

fn main() {}
