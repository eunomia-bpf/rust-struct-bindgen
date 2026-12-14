# rust-struct-bindgen

Here the repo of `rust-struct-bindgen`, a rust source code generator to read & write native structs with BTF.

There are three crates:
- `rust-struct-bindgen-impl`: The core implementation, which accepts a `btf::types::Btf` and yields a `TokenStream` represented rust source code.
- `rust-struct-bindgen-proc-macro`: A wrapper for the `impl`, provides convenience for using `rust-struct-bindgen` in rust sources.
- `rust-struct-bindgen-cli`: Another wrapper. Which accepts btf file path from command line argument and prints the output source code to stdout or writes to file

For detailed docs, refer to the doc in `lib.rs` of `rust-struct-bindgen-impl`

# Build & Usage

Only the CLI crate can be used seperately. To use that, simply run `cargo run` or `cargo build`.

If you prefer, you can also install the CLI with running `cargo install --path .` in the `rust-struct-bindgen-cli` directory.

```console
Usage: rust-struct-bindgen-cli [OPTIONS] <FILE_PATH>

Arguments:
  <FILE_PATH>  The ELF file path. If with `use_btf`, should be the btf archive path

Options:
  -b, --btf                      The provided file is a plain btf archive
  -f, --format                   Formatted the generated code (Rust only). Requires the installation of `rustfmt`
      --lang <LANG>              Output language [default: rust] [possible values: rust, go, c]
      --go-package <GO_PACKAGE>  Package name of the generated Go file [default: main]
  -o <OUT_FILE>                  Out file. If not given, print to stdout
  -h, --help                     Print help
  -V, --version                  Print version
```

For example, you can invoke the CLI in the following syntax:

```console
rust-struct-bindgen-cli simple_prog.bpf.o -f -o dump.rs
```

Will generate bindings for `simple_prog.bpf.o` (which is an ELF file) , format the generated sources, and write the result to `dump.rs`.

## Go output

With `--lang go`, the CLI emits a Go file instead: for every named struct and enum in the BTF, a Go type plus `FromBytes(b []byte) error` and `ToBytes() ([]byte, error)` methods that read and write the C layout (little endian, at the BTF offsets). `char` arrays become `string`, other arrays become fixed-size Go arrays, pointers become `uint64`, and field names become exported CamelCase (`str_arr` becomes `StrArr`).

```console
rust-struct-bindgen-cli --lang go --go-package main event.bpf.o -o event.go
```

Bitfields are rejected as in the Rust output, and fields whose type is a union or an anonymous struct are not supported. The Go tests live in `rust-struct-bindgen-impl/tests/go` and run from `cargo test` when `go` is on `PATH`.

## C output

With `--lang c`, the CLI emits a C header with a packed copy of every named struct, as `c-struct-bindgen` does: the padding the compiler would insert is written out as `char __padN[...]` fields, pointers become `uint64_t`, and each struct is followed by a `static_assert` on its size, so the copy has the BPF layout on any host. Integer fields use fixed-width types, enum fields an integer of the enum's size, and nested structs are emitted before the structs that use them.

```console
rust-struct-bindgen-cli --lang c event.bpf.o -o event.h
```

The C tests live in `rust-struct-bindgen-impl/tests/c`; they check every field offset against the BTF with a C compiler when `cc` is on `PATH`.
