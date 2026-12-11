use wasip2::filesystem::preopens::get_directories;
use wasip2::filesystem::types::{Descriptor, DescriptorFlags, OpenFlags, PathFlags};
use wasip2::io::streams::StreamError;

const FILENAME: &str = "test.txt";

fn read_all(file: &Descriptor) -> Vec<u8> {
    let stream = file.read_via_stream(0).expect("read_via_stream");
    let mut buf = Vec::new();
    loop {
        match stream.blocking_read(100) {
            Ok(chunk) => buf.extend(chunk),
            Err(StreamError::Closed) => return buf,
            Err(e) => panic!("reading file: {e:?}"),
        }
    }
}

fn main() {
    let preopens = get_directories();
    let (dir, _) = &preopens[0];

    let file = dir
        .open_at(
            PathFlags::empty(),
            FILENAME,
            OpenFlags::CREATE,
            DescriptorFlags::WRITE,
        )
        .expect("creating a file for writing");
    file.write_via_stream(0)
        .expect("write_via_stream")
        .blocking_write_and_flush(b"this content will be truncated!")
        .expect("writing file content");
    drop(file);

    let file = dir
        .open_at(
            PathFlags::empty(),
            FILENAME,
            OpenFlags::CREATE | OpenFlags::TRUNCATE,
            DescriptorFlags::READ | DescriptorFlags::WRITE,
        )
        .expect("opening the file with truncation");
    assert_eq!(file.stat().expect("stat").size, 0, "size after truncation");
    assert_eq!(read_all(&file), b"", "contents after truncation");
    drop(file);

    dir.unlink_file_at(FILENAME).expect("removing a file");
}
