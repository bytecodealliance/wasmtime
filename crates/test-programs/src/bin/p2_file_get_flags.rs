//! p2 has no `set-flags`; append mode is chosen per stream. Check that an
//! append stream and an offset write stream on one descriptor behave
//! independently.

use wasip2::filesystem::preopens::get_directories;
use wasip2::filesystem::types::{DescriptorFlags, OpenFlags, PathFlags};

const FILE_NAME: &str = "file";

fn main() {
    let preopens = get_directories();
    let (dir, _) = &preopens[0];

    let file = dir
        .open_at(
            PathFlags::empty(),
            FILE_NAME,
            OpenFlags::CREATE,
            DescriptorFlags::READ | DescriptorFlags::WRITE,
        )
        .expect("opening a file");
    let flags = file.get_flags().expect("get_flags");
    assert!(flags.contains(DescriptorFlags::READ | DescriptorFlags::WRITE));

    let read = |offset: u64| {
        file.read_via_stream(offset)
            .expect("read_via_stream")
            .blocking_read(100)
            .expect("reading file")
    };

    // Appending writes at the end, each time.
    let append = file.append_via_stream().expect("append_via_stream");
    append.blocking_write_and_flush(&[0; 100]).expect("append");
    append.blocking_write_and_flush(&[1; 100]).expect("append");
    drop(append);
    assert_eq!(read(0), [0; 100]);
    assert_eq!(read(100), [1; 100]);

    // A write stream at an offset overwrites existing data.
    file.write_via_stream(0)
        .expect("write_via_stream")
        .blocking_write_and_flush(&[2; 100])
        .expect("overwrite");
    assert_eq!(read(0), [2; 100]);
    assert_eq!(read(100), [1; 100]);
    drop(file);

    let stat = dir
        .stat_at(PathFlags::empty(), FILE_NAME)
        .expect("stat path");
    assert_eq!(stat.size, 200, "expected a file size of 200");

    dir.unlink_file_at(FILE_NAME).expect("unlinking file");
}
