//! Tests different cases of sending bodies shorter or longer than the declared
//! `Content-Length`.

use futures::join;
use test_programs::p3::wasi::http::client;
use test_programs::p3::wasi::http::types::{ErrorCode, Headers, Method, Request, Scheme};
use test_programs::p3::{wit_future, wit_stream};

struct Component;

test_programs::p3::export!(Component);

/// Sends a request and returns the results of sending the request and of
/// transmitting it.
async fn send(
    contents: Option<&[u8]>,
    content_length: u64,
) -> (Result<(), ErrorCode>, Result<(), ErrorCode>) {
    let (contents_tx, contents_rx) = match contents {
        Some(_) => {
            let (tx, rx) = wit_stream::new();
            (Some(tx), Some(rx))
        }
        None => (None, None),
    };
    let (_, trailers_rx) = wit_future::new(|| Ok(None));
    let (request, transmit) = Request::new(
        Headers::from_list(&[(
            "content-length".to_string(),
            content_length.to_string().into(),
        )])
        .unwrap(),
        contents_rx,
        trailers_rx,
        None,
    );
    request.set_method(&Method::Post).unwrap();
    request.set_scheme(Some(&Scheme::Http)).unwrap();
    request.set_authority(Some("p3-test-record")).unwrap();
    request.set_path_with_query(Some("/")).unwrap();

    let (sent, transmitted, ()) = join!(
        async { client::send(request).await.map(drop) },
        async { transmit.await },
        async {
            if let (Some(mut tx), Some(contents)) = (contents_tx, contents) {
                // Whether the host accepts the write does not matter: the
                // error is checked below.
                _ = tx.write_all(contents.to_vec()).await;
            }
        },
    );
    (sent, transmitted)
}

impl test_programs::p3::exports::wasi::cli::run::Guest for Component {
    async fn run() -> Result<(), ()> {
        let cases: [(Option<&[u8]>, _, _); 5] = [
            // No contents stream
            (None, 1, Some(0)),
            // Too short
            (Some(b""), 100, Some(0)),
            (Some(b"hello"), 6, Some(5)),
            // Too long
            (Some(b"hello world!"), 11, Some(12)),
            // Exact
            (Some(b"helloworld"), 10, None),
        ];
        for (contents, content_length, error) in cases {
            let (sent, transmitted) = send(contents, content_length).await;
            let expected = match error {
                Some(n) => Err(ErrorCode::HttpRequestBodySize(Some(n))),
                None => Ok(()),
            };
            assert_eq!(
                format!("{sent:?}"),
                format!("{expected:?}"),
                "send result for {contents:?}"
            );
            assert_eq!(
                format!("{transmitted:?}"),
                format!("{expected:?}"),
                "transmission result for {contents:?}"
            );
        }
        Ok(())
    }
}

fn main() {}
