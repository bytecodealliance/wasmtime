//! `transmit` from `request::new` must resolve once the request has been sent,
//! even if the response body stalls and has not been consumed yet.
use core::pin::pin;
use futures::future::{Either, select};
use std::time::Duration;

use wasip3::clocks::monotonic_clock;
use wasip3::http::client;
use wasip3::http::types::{ErrorCode, Headers, Method, Request, RequestOptions, Response, Scheme};
use wasip3::{wit_future, wit_stream};

fn main() {
    wit_bindgen::block_on(async {
        let addr = wasip3::cli::environment::get_environment()
            .into_iter()
            .find_map(|(k, v)| k.eq("HTTP_SERVER").then_some(v))
            .unwrap();

        let options = RequestOptions::new();
        let between_bytes = Duration::from_millis(100).as_nanos() as u64;
        options
            .set_between_bytes_timeout(Some(between_bytes))
            .unwrap();

        let (_, trailers) = wit_future::new(|| Ok(None));
        let (request, transmit) = Request::new(Headers::new(), None, trailers, Some(options));
        request.set_method(&Method::Get).unwrap();
        request.set_scheme(Some(&Scheme::Http)).unwrap();
        request.set_authority(Some(&addr)).unwrap();
        request.set_path_with_query(Some("/")).unwrap();

        let response = client::send(request).await.unwrap();
        let timeout = pin!(monotonic_clock::wait_for(
            Duration::from_secs(3).as_nanos() as u64
        ));
        match select(pin!(async { transmit.await }), timeout).await {
            Either::Left((res, _)) => res.unwrap(),
            Either::Right(((), _)) => {
                panic!("`transmit` did not resolve before the response body was consumed")
            }
        }

        let (_, result_rx) = wit_future::new(|| Ok(()));
        let (body_rx, trailers_rx) = Response::consume_body(response, result_rx);
        let _ = body_rx.collect().await;
        assert!(matches!(
            trailers_rx.await,
            Err(ErrorCode::ConnectionReadTimeout)
        ));

        // Dropping a `POST` body unread before the I/O future fails must
        // report the I/O error on `transmit` rather than `Ok(())`.
        let (_contents_tx, contents_rx) = wit_stream::new();
        let (_trailers_tx, trailers_rx) = wit_future::new(|| Ok(None));
        let (request, transmit) =
            Request::new(Headers::new(), Some(contents_rx), trailers_rx, None);
        request.set_method(&Method::Post).unwrap();
        request.set_scheme(Some(&Scheme::Http)).unwrap();
        request
            .set_authority(Some("p3-test-drop-body-err"))
            .unwrap();
        request.set_path_with_query(Some("/")).unwrap();

        let _response = client::send(request).await.unwrap();
        assert!(matches!(transmit.await, Err(ErrorCode::HttpProtocolError)));
        Ok::<(), ()>(())
    })
    .unwrap()
}
