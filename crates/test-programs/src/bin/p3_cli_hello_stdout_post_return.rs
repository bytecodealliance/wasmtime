mod bindings {
    wit_bindgen::generate!({
        inline: "
            package local:post-return-cli;
            world post-return-cli {
                export local:local/run;
            }
        ",
        path: "../misc/component-async-tests/wit",
        world: "local:post-return-cli/post-return-cli",
    });

    use super::Component;
    export!(Component);
}

use wasip3::wit_stream;

struct Component;

// Exports an async `run` distinct from std's `wasi:cli/run`, so it's invoked
// with `--invoke 'local:local/run.run()'`.
impl bindings::exports::local::local::run::Guest for Component {
    async fn run() {
        let (mut tx, rx) = wit_stream::new();
        wit_bindgen::spawn_local(async move {
            wasip3::cli::stdout::write_via_stream(rx).await.unwrap();
        });
        tx.write_all(b"hello, world\n".to_vec()).await;
        wit_bindgen::spawn_local(async move {
            // Yield a few times to allow the host to accept and process
            // the `run` result.
            for _ in 0..10 {
                wit_bindgen::yield_async().await;
            }
            tx.write_all(b"hello again, after return\n".to_vec()).await;
            drop(tx);
        });
    }
}

// Unused function; required since this file is built as a `bin`:
fn main() {}
