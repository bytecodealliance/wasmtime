use wasip2::filesystem::preopens::get_directories;
use wasip2::filesystem::types::{Descriptor, DescriptorFlags, OpenFlags, PathFlags};

fn open(dir: &Descriptor, path: &str, flags: DescriptorFlags) -> Descriptor {
    dir.open_at(
        PathFlags::empty(),
        path,
        OpenFlags::CREATE,
        DescriptorFlags::READ | DescriptorFlags::WRITE | flags,
    )
    .expect("opening a file")
}

fn test_read_write_at_offset(dir: &Descriptor) {
    let file = open(dir, "file", DescriptorFlags::empty());

    assert_eq!(file.write(&[0, 1, 2, 3], 0).expect("write at 0"), 4);
    assert_eq!(
        file.read(4, 0).expect("read at 0"),
        (vec![0, 1, 2, 3], false)
    );

    // Zero-length reads.
    assert_eq!(file.read(0, 0).expect("zero-length read").0, vec![]);
    assert_eq!(file.read(0, 4).expect("zero-length read at end").0, vec![]);

    // A read crossing the end returns what's left; a read at the end reports
    // end-of-file.
    assert_eq!(file.read(4, 2).expect("read at 2").0, vec![2, 3]);
    assert_eq!(file.read(4, 4).expect("read at end"), (vec![], true));

    assert_eq!(file.write(&[1, 0], 2).expect("write at 2"), 2);
    assert_eq!(file.read(4, 0).expect("read at 0").0, vec![0, 1, 1, 0]);

    drop(file);
    dir.unlink_file_at("file").expect("removing a file");
}

fn test_write_past_end(dir: &Descriptor) {
    let file = open(dir, "file2", DescriptorFlags::empty());

    // A zero-length write past the end doesn't change the size.
    assert_eq!(file.write(&[], 50).expect("zero-length write at 50"), 0);
    assert_eq!(file.stat().expect("stat").size, 0);

    // A one-byte write past the end extends the file.
    assert_eq!(file.write(&[0], 50).expect("write at 50"), 1);
    assert_eq!(file.stat().expect("stat").size, 51);

    drop(file);
    dir.unlink_file_at("file2").expect("removing a file");
}

fn main() {
    let preopens = get_directories();
    let (dir, _) = &preopens[0];

    test_read_write_at_offset(dir);
    test_write_past_end(dir);
}
