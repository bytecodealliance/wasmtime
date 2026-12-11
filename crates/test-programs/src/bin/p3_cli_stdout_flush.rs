//! Writes a prompt without a newline, then waits for stdin.

use wasip3::wit_stream;

struct Component;

wasip3::cli::command::export!(Component);

impl wasip3::exports::cli::run::Guest for Component {
    async fn run() -> Result<(), ()> {
        let (mut tx, rx) = wit_stream::new();
        futures::join!(
            async { wasip3::cli::stdout::write_via_stream(rx).await.unwrap() },
            async {
                assert!(tx.write_all(b"READY".to_vec()).await.is_empty());

                let (mut stdin, _result) = wasip3::cli::stdin::read_via_stream();
                let _ = stdin.read(Vec::with_capacity(1)).await;

                drop(tx);
            },
        );
        Ok(())
    }
}

fn main() {
    unreachable!();
}
