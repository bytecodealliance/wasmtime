use wasip2::filesystem::preopens::get_directories;
use wasip2::filesystem::types::{Descriptor, DescriptorFlags, ErrorCode, OpenFlags, PathFlags};

fn create_file(dir: &Descriptor, path: &str) {
    dir.open_at(
        PathFlags::empty(),
        path,
        OpenFlags::CREATE,
        DescriptorFlags::empty(),
    )
    .expect("creating a file");
}

fn test_readlink(dir: &Descriptor, target: &str) {
    create_file(dir, target);
    dir.symlink_at(target, "symlink")
        .expect("creating a symlink");

    assert_eq!(dir.readlink_at("symlink").expect("readlink"), target);

    // Not a symlink.
    assert_eq!(dir.readlink_at(target), Err(ErrorCode::Invalid));

    dir.unlink_file_at(target).expect("removing a file");
    dir.unlink_file_at("symlink").expect("removing a symlink");
}

fn main() {
    let preopens = get_directories();
    let (dir, _) = &preopens[0];

    test_readlink(dir, "target");
    test_readlink(dir, "Действие");
}
