use wasip3::http::types::{ErrorCode, Fields, Request, Response};
use wasip3::wit_future;

struct T;

wasip3::http::service::export!(T);

impl wasip3::exports::http::handler::Guest for T {
    async fn handle(_request: Request) -> Result<Response, ErrorCode> {
        let (body_result_tx, body_result_rx) = wit_future::new(|| Ok(None));
        let (response, _future_result) = Response::new(Fields::new(), None, body_result_rx);
        drop(body_result_tx);

        wit_bindgen::spawn_local(async move {
            for _ in 0..10 {
                wit_bindgen::yield_async().await;
            }
            println!("please see me");
        });
        Ok(response)
    }
}

fn main() {
    unreachable!()
}
