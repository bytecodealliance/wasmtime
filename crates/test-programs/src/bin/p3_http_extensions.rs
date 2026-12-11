use wasip3::{
    exports::http::handler::Guest as Handler,
    http::{
        client,
        types::{ErrorCode, Request, Response, Scheme},
    },
};

struct Component;

wasip3::http::service::export!(Component);

impl Handler for Component {
    // Forward the incoming request resource itself, rather than a new request,
    // and return the upstream response resource unchanged, so the host can
    // check what survives each trip through the guest.
    async fn handle(request: Request) -> Result<Response, ErrorCode> {
        request.set_scheme(Some(&Scheme::Http)).unwrap();
        request.set_authority(Some("p3-test-extensions")).unwrap();
        request.set_path_with_query(Some("/")).unwrap();
        client::send(request).await
    }
}

fn main() {}
