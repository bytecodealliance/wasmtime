use cranelift_assembler_x64_meta as meta;
use std::env;
use std::fs::File;
use std::io::Write;
use std::path::Path;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");

    let out_dir = env::var("OUT_DIR").expect("The OUT_DIR environment variable must be set");
    let out_dir = Path::new(&out_dir);
    let built_files = [meta::generate_rust_assembler(out_dir, "assembler.rs")];

    // Generating this additional bit of Rust is necessary for listing the
    // generated files.
    let mut vec_of_built_files = File::create(out_dir.join("generated-files.rs")).unwrap();
    writeln!(vec_of_built_files, "vec![").unwrap();
    for file in &built_files {
        writeln!(vec_of_built_files, "  {:?}.into(),", file.display()).unwrap();
    }
    writeln!(vec_of_built_files, "]").unwrap();

    #[cfg(feature = "fuzz")]
    xed::build(out_dir);
}

#[cfg(feature = "fuzz")]
mod xed {
    use sha2::{Digest, Sha256};
    use std::env;
    use std::ffi::OsString;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    struct Source {
        name: &'static str,
        repo: &'static str,
        rev: &'static str,
        sha256: &'static str,
    }

    const XED: Source = Source {
        name: "xed",
        repo: "https://github.com/intelxed/xed",
        rev: "65b44abb914477fa25fbe78f0dcc6abd4d6586f1", // v2026.11.29
        sha256: "973ecb2a2f11952086462eccd4672157e86dc29ebf57d57bd9024a1bbb0ae5ed",
    };

    const MBUILD: Source = Source {
        name: "mbuild",
        repo: "https://github.com/intelxed/mbuild",
        rev: "1b437e409221a2b5703b4d8896baa20d43e4ba1a",
        sha256: "0d52a3ffd872e69f03c58260e4ced0690e164d944ac670feaa41aa690a80300c",
    };

    pub fn build(out_dir: &Path) {
        println!("cargo:rerun-if-changed=src/xed-shim.c");

        let xed_src = fetch(out_dir, &XED);
        let mbuild_src = fetch(out_dir, &MBUILD);
        let install_dir = build_xed(out_dir, &xed_src, &mbuild_src);

        cc::Build::new()
            .include(install_dir.join("include/xed"))
            .file("src/xed-shim.c")
            .compile("xed-shim");
        // On Windows mbuild names static libraries `xed.lib` regardless of
        // the compiler, but MinGW-targeting rustc looks for `libxed.a`; copy
        // the archive to whichever name rustc expects.
        let lib_dir = install_dir.join("lib");
        let (want, other) = if env::var("CARGO_CFG_TARGET_ENV").unwrap() == "msvc" {
            ("xed.lib", "libxed.a")
        } else {
            ("libxed.a", "xed.lib")
        };
        if !lib_dir.join(want).exists() {
            fs::copy(lib_dir.join(other), lib_dir.join(want)).unwrap();
        }
        println!("cargo:rustc-link-search=native={}", lib_dir.display());
        println!("cargo:rustc-link-lib=static=xed");
    }

    fn fetch(out_dir: &Path, src: &Source) -> PathBuf {
        let unpacked = out_dir.join(format!("{}-{}", src.name, src.rev));
        let stamp = unpacked.join(".cranelift-sha256");
        if fs::read_to_string(&stamp).is_ok_and(|s| s == src.sha256) {
            return unpacked;
        }
        if unpacked.exists() {
            fs::remove_dir_all(&unpacked).unwrap();
        }

        let tarball = out_dir.join(format!("{}-{}.tar.gz", src.name, src.rev));
        let url = format!("{}/archive/{}.tar.gz", src.repo, src.rev);
        run(Command::new("curl")
            .args(["--fail", "--silent", "--show-error", "--location"])
            .args(["--retry", "3"])
            .arg("--output")
            .arg(&tarball)
            .arg(&url));

        let actual = format!("{:x}", Sha256::digest(fs::read(&tarball).unwrap()));
        if actual != src.sha256 {
            panic!(
                "checksum mismatch for {url}\n  expected: {}\n  actual:   {actual}",
                src.sha256
            );
        }
        run(Command::new("tar")
            .arg("xzf")
            .arg(&tarball)
            .arg("-C")
            .arg(out_dir));
        fs::remove_file(&tarball).unwrap();
        fs::write(&stamp, src.sha256).unwrap();
        unpacked
    }

    fn build_xed(out_dir: &Path, xed_src: &Path, mbuild_src: &Path) -> PathBuf {
        let build_dir = out_dir.join("xed-build");
        let install_dir = out_dir.join("xed-install");
        for dir in [&build_dir, &install_dir] {
            if dir.exists() {
                fs::remove_dir_all(dir).unwrap();
            }
        }
        fs::create_dir_all(&build_dir).unwrap();

        let target = cc::Build::new();
        let compiler = target.get_compiler();
        let archiver = target.get_archiver();
        let flavor = if compiler.is_like_msvc() {
            "ms"
        } else if compiler.is_like_clang() {
            "clang"
        } else {
            "gnu"
        };
        // mbuild apparently only uses this to add `-m32`/`-m64`, and rejects
        // CPUs it does not know about, so any other architecture is passed as
        // `aarch64`, which adds no flags.
        let host_cpu = match env::var("CARGO_CFG_TARGET_ARCH").unwrap().as_str() {
            "x86_64" => "x86-64",
            "x86" => "ia32",
            _ => "aarch64",
        };
        let mut ccflags = OsString::new();
        for arg in compiler.args() {
            ccflags.push(" ");
            ccflags.push(arg);
        }
        // XED's generated tables, compiled with `cc`'s `-ffunction-sections
        // -fdata-sections`, exceed the regular COFF section limit with MinGW
        // ("file too big").
        if env::var("CARGO_CFG_TARGET_OS").unwrap() == "windows" && !compiler.is_like_msvc() {
            ccflags.push(" -Wa,-mbig-obj");
        }

        let jobs = env::var("NUM_JOBS").unwrap_or_else(|_| "1".to_string());
        let mut cmd = python();
        cmd.current_dir(&build_dir)
            .env("PYTHONPATH", mbuild_src)
            .env("PYTHONDONTWRITEBYTECODE", "1")
            .env("LC_ALL", "C")
            .envs(compiler.env().iter().map(|(k, v)| (k, v)))
            .arg("-B")
            .arg(xed_src.join("mfile.py"))
            .arg("install")
            .arg("--no-encoder") // Only the decoder (and formatter) are used.
            .arg("--no-werror")
            .arg(format!("--jobs={jobs}"))
            .arg(format!("--compiler={flavor}"))
            .arg(concat("--cc=", compiler.path()))
            .arg(concat("--ar=", archiver.get_program()))
            .arg(format!("--host-cpu={host_cpu}"))
            .arg(concat("--extra-ccflags=", &ccflags))
            .arg(concat("--build-dir=", &build_dir.join("obj")))
            .arg(concat("--install-dir=", &install_dir));

        // Fool `mbuild` into using the toolchain that `cc` selected and found.
        // This is likely super brittle and may change in the future, but for
        // now it gets the job done.
        if compiler.is_like_msvc() && compiler.path().is_absolute() {
            let bin = compiler.path().parent().unwrap();
            if env::var_os("VCINSTALLDIR").is_none() {
                if let Some(vc) = compiler.path().ancestors().nth(7) {
                    cmd.env("VCINSTALLDIR", vc);
                }
            }
            let mut toolchain = OsString::from("--toolchain=");
            toolchain.push(bin);
            toolchain.push("\\");
            cmd.arg(toolchain);
        }
        run(&mut cmd);
        return install_dir;

        fn concat(a: &str, b: impl AsRef<std::ffi::OsStr>) -> OsString {
            let mut s = OsString::from(a);
            s.push(b);
            s
        }
    }

    fn python() -> Command {
        for candidate in ["python3"] {
            let ok = Command::new(candidate)
                .arg("--version")
                .output()
                .is_ok_and(|o| o.status.success());
            if ok {
                return Command::new(candidate);
            }
        }
        Command::new("python")
    }

    fn run(cmd: &mut Command) {
        eprintln!("running: {cmd:?}");
        let status = cmd
            .status()
            .unwrap_or_else(|e| panic!("failed to spawn {cmd:?}: {e}"));
        if !status.success() {
            panic!("command failed with {status}: {cmd:?}");
        }
    }
}
