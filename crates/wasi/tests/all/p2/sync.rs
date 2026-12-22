use crate::store::{Ctx, MyWasiCtx};
use std::path::Path;
use test_programs_artifacts::*;
use wasmtime::Result;
use wasmtime::component::{Component, Linker};
use wasmtime_wasi::WasiCtxBuilder;
use wasmtime_wasi::p2::add_to_linker_sync;
use wasmtime_wasi::p2::bindings::sync::Command;

fn run(path: &str, with_builder: impl Fn(&mut WasiCtxBuilder)) -> Result<()> {
    run_with_workspace_setup(path, |_| Ok(()), with_builder)
}

fn run_with_workspace_setup(
    path: &str,
    setup: impl Fn(&Path) -> Result<()>,
    with_builder: impl Fn(&mut WasiCtxBuilder),
) -> Result<()> {
    let path = Path::new(path);
    let name = path.file_stem().unwrap().to_str().unwrap();
    let engine = test_programs_artifacts::engine(|_| {});
    let mut linker = Linker::new(&engine);
    add_to_linker_sync(&mut linker)?;

    let component = Component::from_file(&engine, path)?;

    for blocking in [false, true] {
        let (mut store, _td) = Ctx::new_with_workspace_setup(&engine, name, &setup, |builder| {
            with_builder(builder);
            builder.allow_blocking_current_thread(blocking);
            MyWasiCtx::new(builder.build())
        })?;
        let command = Command::instantiate(&mut store, &component, &linker)?;
        command
            .wasi_cli_run()
            .call_run(&mut store)?
            .map_err(|()| wasmtime::format_err!("run returned a failure"))?;
    }
    Ok(())
}

foreach_p2!(assert_test_exists);
foreach_p2adapted!(assert_test_exists);

// Below here is mechanical: there should be one test for every binary in
// wasi-tests.
#[test_log::test]
fn p2adapted_fd_filestat_get() {
    run(P2ADAPTED_FD_FILESTAT_GET_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2adapted_stat_extreme_host_mtime() {
    run_with_workspace_setup(
        P2ADAPTED_STAT_EXTREME_HOST_MTIME_COMPONENT,
        crate::store::prepare_extreme_mtime_fixture,
        |_| {},
    )
    .unwrap()
}
#[test_log::test]
fn p2adapted_fd_flags_set() {
    run(P2ADAPTED_FD_FLAGS_SET_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2adapted_fd_readdir() {
    run(P2ADAPTED_FD_READDIR_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2adapted_file_pread_pwrite() {
    run(P2ADAPTED_FILE_PREAD_PWRITE_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2adapted_file_read_write() {
    run(P2ADAPTED_FILE_READ_WRITE_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2adapted_file_seek_tell() {
    run(P2ADAPTED_FILE_SEEK_TELL_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2adapted_file_truncation() {
    run(P2ADAPTED_FILE_TRUNCATION_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2adapted_file_unbuffered_write() {
    run(P2ADAPTED_FILE_UNBUFFERED_WRITE_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2adapted_poll_oneoff_files() {
    run(P2ADAPTED_POLL_ONEOFF_FILES_COMPONENT, |_| {}).unwrap()
}

#[test_log::test]
fn p2adapted_readlink() {
    run(P2ADAPTED_READLINK_COMPONENT, |_| {}).unwrap()
}

#[test_log::test]
fn p2adapted_path_rename_trailing_slashes() {
    let fixture = crate::store::SandboxFixture::new().unwrap();
    run(P2ADAPTED_PATH_RENAME_TRAILING_SLASHES_COMPONENT, |b| {
        fixture.configure_wasi(b)
    })
    .expect("run guest");
    fixture.assert_secure();
}

#[test_log::test]
fn p2adapted_renumber() {
    run(P2ADAPTED_RENUMBER_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2adapted_stdio_isatty() {
    // If the test process is setup such that stdio is a terminal:
    if test_programs_artifacts::stdio_is_terminal() {
        // Inherit stdio, test asserts each is not tty:
        run(P2ADAPTED_STDIO_ISATTY_COMPONENT, |b| {
            b.inherit_stdio();
        })
        .unwrap()
    }
}
#[test_log::test]
fn p2adapted_stdio_not_isatty() {
    // Don't inherit stdio, test asserts each is not tty:
    run(P2ADAPTED_STDIO_NOT_ISATTY_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2adapted_unicode_output() {
    run(P2ADAPTED_UNICODE_OUTPUT_COMPONENT, |b| {
        b.inherit_stdio();
    })
    .unwrap()
}
#[test_log::test]
fn p2adapted_file_write() {
    run(P2ADAPTED_FILE_WRITE_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2adapted_path_open_lots() {
    run(P2ADAPTED_PATH_OPEN_LOTS_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2adapted_sleep_quickly_but_lots() {
    run(P2ADAPTED_SLEEP_QUICKLY_BUT_LOTS_COMPONENT, |_| {}).unwrap()
}

#[test_log::test]
fn p2_sleep() {
    run(P2_SLEEP_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2adapted_random() {
    run(P2ADAPTED_RANDOM_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2adapted_bench_instantiation_wasi() {
    run(P2ADAPTED_BENCH_INSTANTIATION_WASI_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_random() {
    run(P2_RANDOM_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_big_random_buf() {
    run(P2_BIG_RANDOM_BUF_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_ip_name_lookup() {
    run(P2_IP_NAME_LOOKUP_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_tcp_sockopts() {
    run(P2_TCP_SOCKOPTS_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_tcp_sample_application() {
    run(P2_TCP_SAMPLE_APPLICATION_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_tcp_states() {
    run(P2_TCP_STATES_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_tcp_streams() {
    run(P2_TCP_STREAMS_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_tcp_bind() {
    run(P2_TCP_BIND_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_tcp_connect() {
    run(P2_TCP_CONNECT_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_tcp_listen() {
    run(P2_TCP_LISTEN_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_tcp_busy_poll() {
    run(P2_TCP_BUSY_POLL_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_udp_sockopts() {
    run(P2_UDP_SOCKOPTS_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_udp_sample_application() {
    run(P2_UDP_SAMPLE_APPLICATION_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_udp_states() {
    run(P2_UDP_STATES_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_udp_stream() {
    run(P2_UDP_STREAM_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_udp_bind() {
    run(P2_UDP_BIND_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_udp_connect() {
    run(P2_UDP_CONNECT_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
// This test is flaky on Windows.  It consistently passes when run by itself but
// consistently fails when run in combination with the `p2::async_` variation,
// and we've thus far been unable to determine the reason.
#[cfg_attr(windows, ignore = "This test is flaky on Windows.")]
// This test is flaky on macOS in CI. One possible reason is that this relies on
// a port being closed which concurrent tests can otherwise re-bind. Another
// reason is that maybe this is just flaky on macOS (LLMs say something about
// the OS rate-limiting ICMP messages if they're to be believed).
#[cfg_attr(target_os = "macos", ignore = "This test is flaky on macOS.")]
fn p2_udp_send_to_closed_receiver() {
    run(P2_UDP_SEND_TO_CLOSED_RECEIVER_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_stream_pollable_correct() {
    run(P2_STREAM_POLLABLE_CORRECT_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_stream_pollable_traps() {
    let e = run(P2_STREAM_POLLABLE_TRAPS_COMPONENT, |_| {}).unwrap_err();
    assert_eq!(
        format!("{}", e.source().expect("trap source")),
        "resource has children"
    )
}
#[test_log::test]
fn p2_pollable_correct() {
    run(P2_POLLABLE_CORRECT_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_pollable_traps() {
    let e = run(P2_POLLABLE_TRAPS_COMPONENT, |_| {}).unwrap_err();
    assert_eq!(
        format!("{}", e.source().expect("trap source")),
        "empty poll list"
    )
}
#[test_log::test]
fn p2adapted_adapter_badfd() {
    run(P2ADAPTED_ADAPTER_BADFD_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_file_read_write() {
    run(P2_FILE_READ_WRITE_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_close_preopen() {
    run(P2_CLOSE_PREOPEN_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_nofollow_errors() {
    run(P2_NOFOLLOW_ERRORS_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_path_exists() {
    run(P2_PATH_EXISTS_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_path_open_create_existing() {
    run(P2_PATH_OPEN_CREATE_EXISTING_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_path_open_missing() {
    run(P2_PATH_OPEN_MISSING_COMPONENT, |_| {}).unwrap()
}

#[test_log::test]
fn p2_path_rename_trailing_slashes() {
    let fixture = crate::store::SandboxFixture::new().unwrap();
    run(P2_PATH_RENAME_TRAILING_SLASHES_COMPONENT, |b| {
        fixture.configure_wasi(b)
    })
    .expect("run guest");
    fixture.assert_secure();
}

#[test_log::test]
fn p2_remove_nonempty_directory() {
    run(P2_REMOVE_NONEMPTY_DIRECTORY_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_symlink_create() {
    run(P2_SYMLINK_CREATE_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_fd_advise() {
    run(P2_FD_ADVISE_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_poll_oneoff_stdio() {
    run(P2_POLL_ONEOFF_STDIO_COMPONENT, |b| {
        b.inherit_stdio();
    })
    .unwrap()
}
#[test_log::test]
fn p2_symlink_filestat() {
    run(P2_SYMLINK_FILESTAT_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_remove_directory() {
    run(P2_REMOVE_DIRECTORY_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_dangling_symlink() {
    run(P2_DANGLING_SYMLINK_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_dir_fd_op_failures() {
    run(P2_DIR_FD_OP_FAILURES_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_fd_filestat_set() {
    run(P2_FD_FILESTAT_SET_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_interesting_paths() {
    run(P2_INTERESTING_PATHS_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_path_filestat() {
    run(P2_PATH_FILESTAT_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_path_link() {
    run(P2_PATH_LINK_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_path_open_dirfd_not_dir() {
    run(P2_PATH_OPEN_DIRFD_NOT_DIR_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_path_open_preopen() {
    run(P2_PATH_OPEN_PREOPEN_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_path_open_read_write() {
    run(P2_PATH_OPEN_READ_WRITE_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_path_rename() {
    run(P2_PATH_RENAME_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_path_symlink_trailing_slashes() {
    run(P2_PATH_SYMLINK_TRAILING_SLASHES_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_symlink_loop() {
    run(P2_SYMLINK_LOOP_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_unlink_file_trailing_slashes() {
    run(P2_UNLINK_FILE_TRAILING_SLASHES_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_dangling_fd() {
    run(P2_DANGLING_FD_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_udp_send_too_much() {
    let e = run(P2_UDP_SEND_TOO_MUCH_COMPONENT, |_| {}).unwrap_err();
    assert_eq!(
        format!("{}", e.source().expect("trap source")),
        "unpermitted: argument exceeds permitted size"
    )
}
#[test_log::test]
fn p2_write_too_much() {
    let e = run(P2_WRITE_TOO_MUCH_COMPONENT, |_| {}).unwrap_err();
    assert_eq!(
        format!("{}", e.source().expect("trap source")),
        "write exceeded budget"
    )
}
#[test_log::test]
fn p2_empty_write() {
    run(P2_EMPTY_WRITE_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_file_settime_overflow() {
    run(P2_FILE_SETTIME_OVERFLOW_COMPONENT, |_| {}).unwrap()
}

#[test_log::test]
fn p2adapted_file_truncation_readonly() {
    run_with_readonly_testfile(P2ADAPTED_FILE_TRUNCATION_READONLY_COMPONENT)
}
#[test_log::test]
fn p2_file_truncation_readonly() {
    run_with_readonly_testfile(P2_FILE_TRUNCATION_READONLY_COMPONENT)
}

fn run_with_readonly_testfile(component_path: &str) {
    use std::path::PathBuf;
    use wasmtime_wasi::FsPerms;

    let prefix = "wasi_components_ro_";
    let tempdir = tempfile::Builder::new()
        .prefix(prefix)
        .tempdir()
        .expect("create readonly tempdir");
    const FILENAME: &str = "test.txt";
    const EXPECTED_CONTENTS: &[u8] = b"read only test file\n";
    let mut file: PathBuf = PathBuf::from(tempdir.path());
    file.push(FILENAME);
    std::fs::write(&file, EXPECTED_CONTENTS).expect("write read only test file");

    run(component_path, |b| {
        b.preopened_dir(tempdir.path(), "readonly", FsPerms::ReadOnly)
            .unwrap();
    })
    .expect("run guest");

    let contents = std::fs::read(&file).expect("read read only test file");
    assert_eq!(EXPECTED_CONTENTS, contents);
}

#[test_log::test]
fn p2adapted_file_hardlink_across_perms() {
    run_with_readonly_testfile(P2ADAPTED_FILE_HARDLINK_ACROSS_PERMS_COMPONENT)
}
#[test_log::test]
fn p2_file_hardlink_across_perms() {
    run_with_readonly_testfile(P2_FILE_HARDLINK_ACROSS_PERMS_COMPONENT)
}
#[test_log::test]
fn p2adapted_file_rename_across_perms() {
    run_with_readonly_testfile(P2ADAPTED_FILE_RENAME_ACROSS_PERMS_COMPONENT)
}
#[test_log::test]
fn p2_file_rename_across_perms() {
    run_with_readonly_testfile(P2_FILE_RENAME_ACROSS_PERMS_COMPONENT)
}

#[test_log::test]
fn p2_file_stream_not_permitted() {
    file_stream_not_permitted(P2_FILE_STREAM_NOT_PERMITTED_COMPONENT)
}

fn file_stream_not_permitted(component_path: &str) {
    use wasmtime_wasi::FsPerms;

    let readonly = tempfile::Builder::new()
        .prefix("wasi_components_stream_np_ro_")
        .tempdir()
        .expect("create readonly tempdir");

    const RO_CONTENTS: &[u8] = b"stream permission test\n";
    std::fs::write(readonly.path().join("stream-perms.txt"), RO_CONTENTS)
        .expect("write readonly test file");

    run(component_path, |b| {
        b.preopened_dir(readonly.path(), "readonly", FsPerms::ReadOnly)
            .unwrap();
    })
    .expect("run p2_file_stream_not_permitted guest");
}

#[test_log::test]
fn p2_clocks_zero_wait() {
    run(P2_CLOCKS_ZERO_WAIT_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_clock_time_get() {
    run(P2_CLOCK_TIME_GET_COMPONENT, |_| {}).unwrap()
}

#[test]
fn p2_environment_named_imports() {
    // intentionally omitted as named imports are just for async bindings right
    // now.
}
#[test_log::test]
fn p2_read_directory() {
    run(P2_READ_DIRECTORY_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_file_read_write_interleaved() {
    run(P2_FILE_READ_WRITE_INTERLEAVED_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_file_pread_pwrite() {
    run(P2_FILE_PREAD_PWRITE_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_file_stream_offsets() {
    run(P2_FILE_STREAM_OFFSETS_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_file_get_flags() {
    run(P2_FILE_GET_FLAGS_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_file_unbuffered_write() {
    run(P2_FILE_UNBUFFERED_WRITE_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_path_open_lots() {
    run(P2_PATH_OPEN_LOTS_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_poll_files() {
    run(P2_POLL_FILES_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_sleep_quickly_but_lots() {
    run(P2_SLEEP_QUICKLY_BUT_LOTS_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_readlink() {
    run(P2_READLINK_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_stdio_not_isatty() {
    run(P2_STDIO_NOT_ISATTY_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_file_truncation() {
    run(P2_FILE_TRUNCATION_COMPONENT, |_| {}).unwrap()
}
#[test_log::test]
fn p2_stdio_isatty() {
    if test_programs_artifacts::stdio_is_terminal() {
        run(P2_STDIO_ISATTY_COMPONENT, |b| {
            b.inherit_stdio();
        })
        .unwrap()
    }
}
#[test_log::test]
fn p2_unicode_output() {
    run(P2_UNICODE_OUTPUT_COMPONENT, |b| {
        b.inherit_stdio();
    })
    .unwrap()
}
#[test_log::test]
fn p2_stat_extreme_host_mtime() {
    run_with_workspace_setup(
        P2_STAT_EXTREME_HOST_MTIME_COMPONENT,
        crate::store::prepare_extreme_mtime_fixture,
        |_| {},
    )
    .unwrap()
}
