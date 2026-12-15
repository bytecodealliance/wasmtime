use wasip2::filesystem::preopens::get_directories;
use wasip2::filesystem::types::{DescriptorFlags, OpenFlags, PathFlags};

// Created by the host with an out-of-range mtime before the test runs.
const FILENAME: &str = "extreme.dat";
const EXPECTED: &[u8] = b"hello";

fn main() {
    let preopens = get_directories();
    let (dir, _) = &preopens[0];

    let stat = dir.stat_at(PathFlags::empty(), FILENAME).expect("stat_at");
    assert_eq!(stat.size, EXPECTED.len() as u64, "size");

    let file = dir
        .open_at(
            PathFlags::empty(),
            FILENAME,
            OpenFlags::empty(),
            DescriptorFlags::READ,
        )
        .expect("open_at");
    let stat = file.stat().expect("stat");
    assert_eq!(stat.size, EXPECTED.len() as u64, "size");

    let contents = file
        .read_via_stream(0)
        .expect("read_via_stream")
        .blocking_read(16)
        .expect("reading file");
    assert_eq!(contents, EXPECTED, "contents");
}
