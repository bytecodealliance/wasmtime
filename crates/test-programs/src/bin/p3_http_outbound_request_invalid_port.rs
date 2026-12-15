use wasip3::http::types::{Method, Scheme};

fn main() {
    wit_bindgen::block_on(async {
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
        Ok::<(), ()>(())
    })
    .unwrap()
}
