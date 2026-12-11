use wasip2::filesystem::preopens::get_directories;
use wasip2::filesystem::types::{DescriptorFlags, OpenFlags, PathFlags};

fn main() {
    let preopens = get_directories();
    let (dir, _) = &preopens[0];

    let reader = dir
        .open_at(
            PathFlags::empty(),
            "file",
            OpenFlags::CREATE,
            DescriptorFlags::READ,
        )
        .expect("create and open file for reading");
    let writer = dir
        .open_at(
            PathFlags::empty(),
            "file",
            OpenFlags::empty(),
            DescriptorFlags::WRITE,
        )
        .expect("opening file for writing");

    // A write through one descriptor is visible to a read through another,
    // without closing the writer.
    let stream = writer.write_via_stream(0).expect("write_via_stream");
    stream.blocking_write_and_flush(&[1]).expect("writing byte");
    let contents = reader
        .read_via_stream(0)
        .expect("read_via_stream")
        .blocking_read(1)
        .expect("reading byte");
    assert_eq!(contents, [1], "written bytes equal read bytes");

    drop(stream);
    drop(writer);
    drop(reader);
    dir.unlink_file_at("file").expect("removing a file");
}
