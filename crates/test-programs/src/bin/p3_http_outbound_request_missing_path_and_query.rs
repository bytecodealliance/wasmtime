use wasip3::http::client::send;
use wasip3::http::types::{Fields, Method, Request, Scheme};
use wasip3::wit_future;

fn main() {
    wit_bindgen::block_on(async {
        let fields = Fields::new();
        let (_, rx) = wit_future::new(|| Ok(None));
        let (req, _) = Request::new(fields, None, rx, None);
        req.set_method(&Method::Get).unwrap();
        req.set_scheme(Some(&Scheme::Https)).unwrap();
        req.set_authority(Some("example.com")).unwrap();

        // Don't set path/query
        // req.set_path_with_query(Some("/")).unwrap();

        let res = send(req).await;
        assert!(res.is_err());
        Ok::<(), ()>(())
    })
    .unwrap()
}
