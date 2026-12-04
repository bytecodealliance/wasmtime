//! Sends a request declaring `content-length: 5` and then tries to write more
//! than that. The writes past the declared length must fail, and the host test
//! asserts that none of their bytes were handed over to be sent.

use test_programs::wasi::http::{outgoing_handler, types as http_types};
use test_programs::wasi::io::streams::StreamError;

fn assert_body_size_error(result: Result<(), StreamError>, expected: u64) {
    let e = match result.expect_err("write should fail") {
        StreamError::LastOperationFailed(e) => http_types::http_error_code(&e),
        StreamError::Closed => panic!("request closed"),
    };
    assert!(
        matches!(e, Some(http_types::ErrorCode::HttpRequestBodySize(Some(n))) if n == expected),
        "unexpected error {e:?}"
    );
}

fn main() {
    let request = http_types::OutgoingRequest::new(
        http_types::Headers::from_list(&[("Content-Length".to_string(), b"5".to_vec())]).unwrap(),
    );
    request.set_method(&http_types::Method::Post).unwrap();
    request.set_scheme(Some(&http_types::Scheme::Http)).unwrap();
    let addr = std::env::var("HTTP_SERVER").unwrap();
    request.set_authority(Some(&addr)).unwrap();
    request.set_path_with_query(Some("/")).unwrap();

    let outgoing_body = request.body().unwrap();
    let response = outgoing_handler::handle(request, None).unwrap();

    {
        let request_body = outgoing_body.write().unwrap();
        request_body.blocking_write_and_flush(b"abc").unwrap();
        // Goes past the declared length: must fail and not be sent.
        assert_body_size_error(request_body.blocking_write_and_flush(b"defghijk"), 11);
        // Every write after that fails as well, even one which would have fit.
        assert_body_size_error(request_body.blocking_write_and_flush(b"x"), 12);
    }

    let e = http_types::OutgoingBody::finish(outgoing_body, None).expect_err("finish should fail");
    assert!(
        matches!(&e, http_types::ErrorCode::HttpRequestBodySize(Some(12))),
        "unexpected error: {e:#?}"
    );

    // Make sure the host has received the request before exiting.
    response.subscribe().block();
    let _ = response.get();
}
