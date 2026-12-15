//! Multiple read and write streams may be active on one descriptor without
//! interfering with each other, and later streams observe earlier writes.

use wasip2::filesystem::preopens::get_directories;
use wasip2::filesystem::types::{Descriptor, DescriptorFlags, OpenFlags, PathFlags};

fn read(file: &Descriptor, offset: u64, len: u64) -> Vec<u8> {
    file.read_via_stream(offset)
        .expect("read_via_stream")
        .blocking_read(len)
        .expect("read")
}

fn main() {
    let preopens = get_directories();
    let (dir, _) = &preopens[0];

    let file = dir
        .open_at(
            PathFlags::empty(),
            "file",
            OpenFlags::CREATE,
            DescriptorFlags::READ | DescriptorFlags::WRITE,
        )
        .expect("opening a file");

    file.write_via_stream(0)
        .expect("write_via_stream")
        .blocking_write_and_flush(b"abcd")
        .expect("write");

    // Two write streams at different offsets, written in alternation.
    let w0 = file.write_via_stream(0).expect("write_via_stream");
    let w2 = file.write_via_stream(2).expect("write_via_stream");
    w0.blocking_write_and_flush(b"W").expect("write");
    w2.blocking_write_and_flush(b"Z").expect("write");
    w0.blocking_write_and_flush(b"X").expect("write");
    w2.blocking_write_and_flush(b"Y").expect("write");
    drop((w0, w2));

    // A read stream opened after the writes sees all of them.
    assert_eq!(read(&file, 0, 4), b"WXZY");

    // Read streams at different offsets don't interfere.
    let r0 = file.read_via_stream(0).expect("read_via_stream");
    let r2 = file.read_via_stream(2).expect("read_via_stream");
    assert_eq!(r0.blocking_read(1).expect("read"), b"W");
    assert_eq!(r2.blocking_read(1).expect("read"), b"Z");
    assert_eq!(r0.blocking_read(1).expect("read"), b"X");
    assert_eq!(r2.blocking_read(1).expect("read"), b"Y");
    drop((r0, r2));

    drop(file);
    dir.unlink_file_at("file").expect("removing a file");
}
