struct Component;

wasip3::cli::command::export!(Component);

impl wasip3::exports::cli::run::Guest for Component {
    async fn run() -> Result<(), ()> {
        let (mut stream, result) = wasip3::cli::stdin::read_via_stream();
        let (sresult, buf) = stream.read(Vec::with_capacity(100)).await;
        assert_eq!(buf, b"hello!".to_vec());
        assert_eq!(sresult, wit_bindgen::StreamResult::Complete(6));

        let (sresult, buf) = stream.read(Vec::with_capacity(100)).await;
        assert!(buf.is_empty());
        assert_eq!(sresult, wit_bindgen::StreamResult::Dropped);

        result.await.unwrap();
        Ok(())
    }
}

fn main() {
    unreachable!();
}
