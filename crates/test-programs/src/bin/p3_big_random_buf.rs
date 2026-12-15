use wasip3::random;

async fn test_big_random_buf() {
    let buf = random::random::get_random_bytes(1024);
    // Chances are pretty good that at least *one* byte will be non-zero in
    // any meaningful random function producing 1024 u8 values.
    assert!(buf.iter().any(|x| *x != 0), "random_get returned all zeros");
}

fn main() {
    wit_bindgen::block_on(async {
        test_big_random_buf().await;
        Ok::<(), ()>(())
    })
    .unwrap()
}
