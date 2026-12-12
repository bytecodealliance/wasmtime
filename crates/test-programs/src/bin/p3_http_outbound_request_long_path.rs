use wasip3::http::types::{Method, Scheme};

fn main() {
    wit_bindgen::block_on(async {
        let addr = wasip3::cli::environment::get_environment()
            .into_iter()
            .find_map(|(k, v)| k.eq("HTTP_SERVER").then_some(v))
            .unwrap();
        // A path of at least 65535 bytes before the `?`, which exceeds the maximum
        // length supported by `http::uri::PathAndQuery`.
        let path = format!("/{}?some=arg", "é".repeat(u16::MAX as usize + 10));
        let res = test_programs::p3::http::request(
            Method::Get,
            Scheme::Http,
            &addr,
            &path,
            None,
            None,
            None,
            None,
            None,
        )
        .await;
        println!("{addr} long path: {res:?}");
        Ok::<(), ()>(())
    })
    .unwrap()
}
