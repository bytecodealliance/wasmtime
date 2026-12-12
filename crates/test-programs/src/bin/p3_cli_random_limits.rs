use wasip3::random;

fn main() {
    wit_bindgen::block_on(async {
        let args = std::env::args().collect::<Vec<_>>();
        let args = args.iter().map(|s| s.as_str()).collect::<Vec<_>>();
        match &args[1..] {
            ["random", n] => {
                random::random::get_random_bytes(n.parse().unwrap());
            }
            ["insecure", n] => {
                random::insecure::get_insecure_random_bytes(n.parse().unwrap());
            }
            other => {
                panic!("unexpected args: {other:?}");
            }
        }
        Ok::<(), ()>(())
    })
    .unwrap()
}
