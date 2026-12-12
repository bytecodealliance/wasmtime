use wasip3::wit_stream;

fn main() {
    wit_bindgen::block_on(async {
        let (mut tx, rx) = wit_stream::new();
        futures::join!(
            async {
                wasip3::cli::stdout::write_via_stream(rx).await.unwrap();
            },
            async {
                tx.write(b"hello, world\n".to_vec()).await;
                drop(tx);
            },
        );
        Ok::<(), ()>(())
    })
    .unwrap()
}
