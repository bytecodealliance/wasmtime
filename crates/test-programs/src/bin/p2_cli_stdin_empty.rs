use test_programs::wasi::cli::stdin;

fn main() {
    let stdin = stdin::get_stdin();

    let data = stdin.read(0).expect("empty read should succeed");
    assert!(data.is_empty());

    let data = stdin
        .blocking_read(0)
        .expect("empty blocking read should succeed");
    assert!(data.is_empty());
}
