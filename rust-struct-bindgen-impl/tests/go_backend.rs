//! Tests for the Go backend.
//!
//! `go_golden` compares the generated sources with the files under `tests/go`
//! (set `BLESS=1` to rewrite them). `go_test` runs the Go tests in `tests/go`
//! against those files; it is skipped when no `go` toolchain is on `PATH`.
//!
//! `tests/assets/nested.bpf.o` is built with
//! `clang -target bpf -g -O2 -c nested.c -o nested.bpf.o`.
use rust_struct_bindgen_impl::{btf::types::Btf, go::generate_go_bindings, object::ElfFile};
use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn generate(obj: &Path, package: &str) -> String {
    let buf = std::fs::read(obj).unwrap();
    let elf = ElfFile::parse(&buf).unwrap();
    let btf = Btf::load(&elf).unwrap();
    generate_go_bindings(&btf, package).unwrap()
}

fn check_golden(obj: PathBuf, package: &str, golden: &str) {
    let generated = generate(&obj, package);
    let golden = root().join("tests/go").join(golden);
    if std::env::var_os("BLESS").is_some() {
        std::fs::write(&golden, &generated).unwrap();
    }
    let expected = std::fs::read_to_string(&golden).unwrap();
    assert_eq!(
        generated,
        expected,
        "{} is out of date; rerun with BLESS=1",
        golden.display()
    );
}

#[test]
fn go_golden() {
    check_golden(
        root().join("../rust-struct-bindgen-proc-macro/assets/simple_prog.bpf.o"),
        "simpleprog",
        "simpleprog/simple_prog.go",
    );
    check_golden(
        root().join("tests/assets/nested.bpf.o"),
        "nested",
        "nested/nested.go",
    );
}

#[test]
fn go_test() {
    if Command::new("go").arg("version").output().is_err() {
        eprintln!("go toolchain not found, skipping");
        return;
    }
    let dir = root().join("tests/go");
    let fmt = Command::new("gofmt")
        .arg("-l")
        .arg(".")
        .current_dir(&dir)
        .output()
        .unwrap();
    assert!(fmt.status.success());
    assert!(
        fmt.stdout.is_empty(),
        "not gofmt-clean: {}",
        String::from_utf8_lossy(&fmt.stdout)
    );
    let status = Command::new("go")
        .args(["test", "-count=1", "./..."])
        .current_dir(&dir)
        .status()
        .unwrap();
    assert!(status.success());
}
