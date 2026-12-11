use wasip3::http::types::{Method, Scheme};

struct Component;

wasip3::cli::command::export!(Component);

impl wasip3::exports::cli::run::Guest for Component {
    async fn run() -> Result<(), ()> {
        let res = test_programs::p3::http::request(
            Method::Get,
            Scheme::Http,
            "localhost:99999",
            "/",
            None,
            None,
            None,
            None,
            None,
        )
        .await;

        assert!(res.is_err());
        Ok(())
    }
}

fn main() {}
