use wasip2::filesystem::preopens::get_directories;
use wasip2::filesystem::types::{
    Descriptor, DescriptorFlags, DescriptorType, DirectoryEntry, OpenFlags, PathFlags,
};

fn read_dir(dir: &Descriptor) -> Vec<DirectoryEntry> {
    let stream = dir.read_directory().expect("read_directory");
    let mut entries = Vec::new();
    while let Some(entry) = stream.read_directory_entry().expect("read_directory_entry") {
        entries.push(entry);
    }
    // Reading past the end keeps returning none.
    assert!(stream.read_directory_entry().expect("past end").is_none());
    entries.sort_by(|a, b| a.name.cmp(&b.name));
    entries
}

fn create_file(dir: &Descriptor, name: &str) {
    dir.open_at(
        PathFlags::empty(),
        name,
        OpenFlags::CREATE,
        DescriptorFlags::empty(),
    )
    .expect("creating a file");
}

fn test_fd_readdir(dir: &Descriptor) {
    // `.` and `..` are not included.
    assert!(read_dir(dir).is_empty(), "directory should be empty");

    create_file(dir, "file");
    dir.create_directory_at("nested")
        .expect("create a directory");
    let nested = dir
        .open_at(
            PathFlags::empty(),
            "nested",
            OpenFlags::DIRECTORY,
            DescriptorFlags::READ,
        )
        .expect("opening nested directory");

    let entries = read_dir(dir);
    let names = entries.iter().map(|e| e.name.as_str()).collect::<Vec<_>>();
    assert_eq!(names, ["file", "nested"]);
    assert_eq!(entries[0].type_, DescriptorType::RegularFile);
    assert_eq!(entries[1].type_, DescriptorType::Directory);

    // An entry identifies the same object as the descriptor opened from it.
    let a = dir
        .metadata_hash_at(PathFlags::empty(), "nested")
        .expect("metadata_hash_at");
    let b = nested.metadata_hash().expect("metadata_hash");
    assert_eq!((a.lower, a.upper), (b.lower, b.upper));

    assert!(read_dir(&nested).is_empty(), "nested should be empty");
    drop(nested);

    dir.unlink_file_at("file").expect("removing a file");
    dir.remove_directory_at("nested")
        .expect("removing a nested directory");
}

fn test_fd_readdir_lots(dir: &Descriptor) {
    for count in 0..1000 {
        create_file(dir, &format!("file.{count}"));
    }
    assert_eq!(read_dir(dir).len(), 1000, "expected 1000 entries");
    for count in 0..1000 {
        dir.unlink_file_at(&format!("file.{count}"))
            .expect("removing a file");
    }
}

fn test_fd_readdir_unicode(dir: &Descriptor) {
    let filename = "Действие";
    create_file(dir, filename);
    let entries = read_dir(dir);
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].name, filename);
    dir.unlink_file_at(filename).expect("removing a file");
}

fn main() {
    let preopens = get_directories();
    let (dir, _) = &preopens[0];

    test_fd_readdir(dir);
    test_fd_readdir_lots(dir);
    test_fd_readdir_unicode(dir);
}
