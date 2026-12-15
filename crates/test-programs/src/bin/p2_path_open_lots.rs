//! Open and drop many descriptors and streams, to catch leaked resources or
//! host file descriptors.

use wasip2::filesystem::preopens::get_directories;
use wasip2::filesystem::types::{Descriptor, DescriptorFlags, OpenFlags, PathFlags};

fn open(dir: &Descriptor, flags: DescriptorFlags) -> Descriptor {
    dir.open_at(PathFlags::empty(), "file", OpenFlags::empty(), flags)
        .expect("opening a file")
}

fn main() {
    let preopens = get_directories();
    let (dir, _) = &preopens[0];

    dir.open_at(
        PathFlags::empty(),
        "file",
        OpenFlags::CREATE,
        DescriptorFlags::empty(),
    )
    .expect("creating a file");

    for _ in 0..2000 {
        let f = open(dir, DescriptorFlags::READ);
        let contents = f
            .read_via_stream(0)
            .expect("read_via_stream")
            .blocking_read(100);
        assert!(contents.is_err(), "readonly file is empty");
    }

    for _ in 0..2000 {
        let f = open(dir, DescriptorFlags::READ);
        assert_eq!(
            f.read(100, 0).expect("read").0,
            vec![],
            "readonly file is empty"
        );
    }

    for _ in 0..2000 {
        let f = open(dir, DescriptorFlags::READ | DescriptorFlags::WRITE);
        f.write_via_stream(0)
            .expect("write_via_stream")
            .blocking_write_and_flush(&[0; 100])
            .expect("write");
    }

    for _ in 0..2000 {
        let f = open(dir, DescriptorFlags::READ | DescriptorFlags::WRITE);
        assert_eq!(f.write(&[0; 100], 0).expect("write"), 100);
    }

    dir.unlink_file_at("file").expect("removing a file");
}
