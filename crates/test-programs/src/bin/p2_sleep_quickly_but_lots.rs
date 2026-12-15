use wasip2::clocks::monotonic_clock::subscribe_duration;
use wasip2::filesystem::preopens::get_directories;
use wasip2::filesystem::types::{DescriptorFlags, OpenFlags, PathFlags};
use wasip2::io::poll::poll;

fn main() {
    // Wait for just one timeout (maybe hitting a fast path)
    let timeout = subscribe_duration(0);
    for _ in 0..1000 {
        assert_eq!(poll(&[&timeout]), [0]);
    }

    // Wait for two timeouts
    let timeout2 = subscribe_duration(0);
    for _ in 0..1000 {
        assert!(!poll(&[&timeout, &timeout2]).is_empty());
    }

    // Wait for a timeout and file stream operations
    let preopens = get_directories();
    let (dir, _) = &preopens[0];
    let file = dir
        .open_at(
            PathFlags::empty(),
            "hello.txt",
            OpenFlags::CREATE,
            DescriptorFlags::READ | DescriptorFlags::WRITE,
        )
        .expect("creating a file for writing");
    let reader = file.read_via_stream(0).expect("read_via_stream");
    let writer = file.write_via_stream(0).expect("write_via_stream");
    let read_ready = reader.subscribe();
    let write_ready = writer.subscribe();
    for _ in 0..1000 {
        assert!(!poll(&[&timeout, &read_ready, &write_ready]).is_empty());
    }
}
