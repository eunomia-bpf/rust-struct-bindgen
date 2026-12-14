//! Tests for the C backend.
//!
//! `c_golden` compares the generated headers with the files under `tests/c`
//! (set `BLESS=1` to rewrite them). When a C compiler (`cc`) is available,
//! `c_layout` compiles each header with a `static_assert` on the offset of
//! every field taken from the BTF, and `c_simple_prog` reads
//! `dumper_test.bin` (written by `simple_prog.c`) into the packed `struct S`.
//!
//! The fixtures under `tests/assets/c-struct-bindgen` are the test objects of
//! eunomia-bpf/c-struct-bindgen (`test/asserts`).
use rust_struct_bindgen_impl::{
    btf::types::{Btf, BtfType},
    c::generate_c_bindings,
    object::ElfFile,
};
use std::path::PathBuf;
use std::process::Command;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// (object, golden header)
fn fixtures() -> Vec<(PathBuf, &'static str)> {
    let assets = root().join("tests/assets");
    vec![
        (
            assets.join("c-struct-bindgen/simple-2dim-array.bpf.o"),
            "simple-2dim-array.h",
        ),
        (
            assets.join("c-struct-bindgen/struct-nesting.bpf.o"),
            "struct-nesting.h",
        ),
        (
            assets.join("c-struct-bindgen/pointer-and-int64.bpf.o"),
            "pointer-and-int64.h",
        ),
        (assets.join("c-struct-bindgen/source.bpf.o"), "source.h"),
        (assets.join("nested.bpf.o"), "nested.h"),
        (
            root().join("../rust-struct-bindgen-proc-macro/assets/simple_prog.bpf.o"),
            "simple_prog.h",
        ),
    ]
}

fn with_btf<T>(obj: &PathBuf, f: impl FnOnce(&Btf) -> T) -> T {
    let buf = std::fs::read(obj).unwrap();
    let elf = ElfFile::parse(&buf).unwrap();
    let btf = Btf::load(&elf).unwrap();
    f(&btf)
}

fn have_cc() -> bool {
    if Command::new("cc").arg("--version").output().is_ok() {
        true
    } else {
        eprintln!("cc not found, skipping");
        false
    }
}

fn cc(args: &[&str]) {
    let out = Command::new("cc")
        .args(["-std=c11", "-Wall", "-Werror"])
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "cc {:?} failed: {}",
        args,
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn c_golden() {
    for (obj, golden) in fixtures() {
        let generated = with_btf(&obj, |btf| generate_c_bindings(btf).unwrap());
        let golden = root().join("tests/c").join(golden);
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
}

#[test]
fn c_layout() {
    if !have_cc() {
        return;
    }
    let tmp = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    for (obj, golden) in fixtures() {
        let mut src = format!(
            "#include <stddef.h>\n#include \"{}\"\n",
            root().join("tests/c").join(golden).display()
        );
        with_btf(&obj, |btf| {
            for ty in btf.types() {
                if let BtfType::Struct(c) = ty {
                    for m in &c.members {
                        src += &format!(
                            "static_assert(offsetof(struct {s}, {f}) == {o}, \"{s}.{f}\");\n",
                            s = c.name,
                            f = m.name,
                            o = m.bit_offset / 8
                        );
                    }
                }
            }
        });
        let file = tmp.join(format!("layout-{}.c", golden));
        std::fs::write(&file, src).unwrap();
        cc(&["-fsyntax-only", file.to_str().unwrap()]);
    }
}

#[test]
fn c_simple_prog() {
    if !have_cc() {
        return;
    }
    let exe = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("simple_prog_test");
    cc(&[
        "-I",
        root().join("tests/c").to_str().unwrap(),
        root().join("tests/c/simple_prog_test.c").to_str().unwrap(),
        "-o",
        exe.to_str().unwrap(),
    ]);
    let dump = root().join("../rust-struct-bindgen-proc-macro/assets/dumper_test.bin");
    let status = Command::new(&exe).arg(dump).status().unwrap();
    assert!(status.success());
}
