use wasip3::clocks::monotonic_clock;
use wasip3::http::types::{ErrorCode, Request, Response};

struct T;

wasip3::http::service::export!(T);

impl wasip3::exports::http::handler::Guest for T {
    async fn handle(_request: Request) -> Result<Response, ErrorCode> {
        monotonic_clock::wait_for(u64::MAX).await;
        unreachable!()
    }
}

fn main() {
    unreachable!()
}
