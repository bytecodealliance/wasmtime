use wasip2::cli::stdout::get_stdout;

fn main() {
    let text = "مرحبا بكم\n";
    get_stdout()
        .blocking_write_and_flush(text.as_bytes())
        .expect("write succeeds");
}
