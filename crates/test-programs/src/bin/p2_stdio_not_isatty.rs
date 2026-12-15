use wasip2::cli::{terminal_stderr, terminal_stdin, terminal_stdout};

fn main() {
    assert!(
        terminal_stdin::get_terminal_stdin().is_none(),
        "stdin is not a tty"
    );
    assert!(
        terminal_stdout::get_terminal_stdout().is_none(),
        "stdout is not a tty"
    );
    assert!(
        terminal_stderr::get_terminal_stderr().is_none(),
        "stderr is not a tty"
    );
}
