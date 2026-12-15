//! p2 has no seek or tell; streams are opened at an explicit offset and
//! advance as they are read or written.

use wasip2::filesystem::preopens::get_directories;
use wasip2::filesystem::types::{Descriptor, DescriptorFlags, OpenFlags, PathFlags};

fn test_stream_offsets(dir: &Descriptor) {
    let file = dir
        .open_at(
            PathFlags::empty(),
            "file",
            OpenFlags::CREATE,
            DescriptorFlags::READ | DescriptorFlags::WRITE,
        )
        .expect("opening a file");

    let data = (0..100u8).collect::<Vec<_>>();
    file.write_via_stream(0)
        .expect("write_via_stream")
        .blocking_write_and_flush(&data)
        .expect("writing to a file");
    assert_eq!(file.stat().expect("stat").size, 100);

    // Reading from the middle.
    let stream = file.read_via_stream(50).expect("read_via_stream at 50");
    assert_eq!(stream.blocking_read(10).expect("read"), &data[50..60]);
    // The stream advances past what it read.
    assert_eq!(stream.blocking_read(10).expect("read"), &data[60..70]);
    drop(stream);

    // Reading starting past the end is immediately closed.
    let stream = file
        .read_via_stream(1000)
        .expect("read_via_stream past end");
    assert!(stream.blocking_read(10).is_err(), "read past end");
    drop(stream);

    // Writing starting past the end extends the file.
    file.write_via_stream(1000)
        .expect("write_via_stream past end")
        .blocking_write_and_flush(&[1])
        .expect("writing past end");
    assert_eq!(file.stat().expect("stat").size, 1001);

    drop(file);
    dir.unlink_file_at("file").expect("deleting a file");
}

fn test_append_stream(dir: &Descriptor) {
    let file = dir
        .open_at(
            PathFlags::empty(),
            "file2",
            OpenFlags::CREATE,
            DescriptorFlags::READ | DescriptorFlags::WRITE,
        )
        .expect("opening a file");

    let stream = file.append_via_stream().expect("append_via_stream");
    stream.blocking_write_and_flush(&[0; 100]).expect("append");
    stream.blocking_write_and_flush(&[1; 10]).expect("append");
    drop(stream);
    assert_eq!(file.stat().expect("stat").size, 110);

    let contents = file
        .read_via_stream(100)
        .expect("read_via_stream")
        .blocking_read(100)
        .expect("read");
    assert_eq!(contents, [1; 10]);

    drop(file);
    dir.unlink_file_at("file2").expect("deleting a file");
}

fn main() {
    let preopens = get_directories();
    let (dir, _) = &preopens[0];

    test_stream_offsets(dir);
    test_append_stream(dir);
}
