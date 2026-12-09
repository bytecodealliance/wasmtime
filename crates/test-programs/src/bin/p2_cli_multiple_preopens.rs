use test_programs::wasi::filesystem::preopens::get_directories;
use test_programs::wasi::filesystem::types::DescriptorType;

fn main() {
    let preopens = get_directories();
    let names = preopens.iter().map(|(_, n)| n.as_str()).collect::<Vec<_>>();
    assert_eq!(names, ["/a", "/b", "/c"]);

    for (dir, name) in preopens.iter() {
        assert_eq!(
            dir.get_type().unwrap(),
            DescriptorType::Directory,
            "preopen {name}"
        );
    }
}
