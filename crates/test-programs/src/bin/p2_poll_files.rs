use wasip2::clocks::monotonic_clock;
use wasip2::filesystem::preopens::get_directories;
use wasip2::filesystem::types::{Descriptor, DescriptorFlags, OpenFlags, PathFlags};
use wasip2::io::poll::poll;

fn test_timeout() {
    let timeout = 5_000_000u64; // 5 milliseconds
    let before = monotonic_clock::now();
    let pollable = monotonic_clock::subscribe_duration(timeout);
    assert_eq!(poll(&[&pollable]), [0]);
    let after = monotonic_clock::now();
    assert!(
        after - before >= timeout,
        "poll should sleep for the specified interval of {timeout}. before: {before}, after: {after}"
    );
}

fn test_file_streams_ready(dir: &Descriptor) {
    let file = dir
        .open_at(
            PathFlags::empty(),
            "readable_file",
            OpenFlags::CREATE,
            DescriptorFlags::READ | DescriptorFlags::WRITE,
        )
        .expect("create readable file");
    file.write_via_stream(0)
        .expect("write_via_stream")
        .blocking_write_and_flush(&[1])
        .expect("write");

    let writable = dir
        .open_at(
            PathFlags::empty(),
            "writable_file",
            OpenFlags::CREATE,
            DescriptorFlags::WRITE,
        )
        .expect("create writable file");

    let reader = file.read_via_stream(0).expect("read_via_stream");
    let writer = writable.write_via_stream(0).expect("write_via_stream");
    let read_ready = reader.subscribe();
    let write_ready = writer.subscribe();

    // File streams are always ready; poll until both have been seen.
    let mut seen = [false; 2];
    while !seen.iter().all(|s| *s) {
        for i in poll(&[&read_ready, &write_ready]) {
            seen[i as usize] = true;
        }
    }
    assert!(read_ready.ready());
    assert!(write_ready.ready());
    assert_eq!(reader.read(1).expect("read"), [1]);
    assert!(writer.check_write().expect("check_write") > 0);

    drop((read_ready, write_ready, reader, writer, file, writable));
    dir.unlink_file_at("readable_file")
        .expect("removing readable_file");
    dir.unlink_file_at("writable_file")
        .expect("removing writable_file");
}

fn test_mixed(dir: &Descriptor) {
    // A file stream is ready long before a far-off timeout.
    let file = dir
        .open_at(
            PathFlags::empty(),
            "file",
            OpenFlags::CREATE,
            DescriptorFlags::READ,
        )
        .expect("create file");
    let reader = file.read_via_stream(0).expect("read_via_stream");
    let read_ready = reader.subscribe();
    let timeout = monotonic_clock::subscribe_duration(60 * 1_000_000_000);
    assert_eq!(poll(&[&timeout, &read_ready]), [1]);
    assert!(!timeout.ready());

    drop((timeout, read_ready, reader, file));
    dir.unlink_file_at("file").expect("removing file");
}

fn main() {
    let preopens = get_directories();
    let (dir, _) = &preopens[0];

    test_timeout();
    test_file_streams_ready(dir);
    test_mixed(dir);
}
