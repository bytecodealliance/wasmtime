use wasip3::http::types::{ErrorCode, Method, Scheme};

fn main() {
    wit_bindgen::block_on(async {
        let (transmit, _response) = test_programs::p3::http::request_with_transmit_result(
            Method::Get,
            Scheme::Other("WS".to_owned()),
            "localhost:3000",
            "/",
            None,
            None,
            None,
            None,
            None,
        )
        .await
        .expect("failed to construct request");

        assert!(matches!(
            transmit
                .expect_err("expected request transmission to fail")
                .downcast::<ErrorCode>()
                .expect("expected a wasi-http ErrorCode"),
            ErrorCode::HttpProtocolError,
        ));
        Ok::<(), ()>(())
    })
    .unwrap()
}
