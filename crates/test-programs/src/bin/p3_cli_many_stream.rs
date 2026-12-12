use wasip3::wit_stream;

fn main() {
    wit_bindgen::block_on(async {
        for _ in 0..200 {
            let (tx, rx) = wit_stream::new();
            let _future = wasip3::cli::stdout::write_via_stream(rx);
            drop(tx);
        }
        Ok::<(), ()>(())
    })
    .unwrap()
}
