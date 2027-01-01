//!  SPDX-License-Identifier: MIT
//!
//! Copyright (c) 2023, eunomia-bpf
//! All rights reserved.
//!

use anyhow::{anyhow, Context};
use clap::{Parser, ValueEnum};
use rust_struct_bindgen_impl::{
    btf::types::Btf, c::generate_c_bindings, c_json::generate_c_json_bindings,
    generate_bindgen_token_stream, go::generate_go_bindings, helper::create_elf_with_btf_section,
    object::ElfFile,
};
#[derive(Clone, Copy, ValueEnum)]
enum Lang {
    Rust,
    Go,
    C,
    /// The C structs plus cJSON marshal/unmarshal functions
    CJson,
}
#[derive(Parser)]
#[command(about, long_about, version)]
struct Args {
    #[arg(
        help = "The provided file is a plain btf archive",
        short = 'b',
        long = "btf"
    )]
    use_btf: bool,
    #[arg(
        help = "Formatted the generated code (Rust only). Requires the installation of `rustfmt`",
        short = 'f',
        long = "format"
    )]
    format: bool,
    #[arg(
        help = "Output language",
        long = "lang",
        value_enum,
        default_value = "rust"
    )]
    lang: Lang,
    #[arg(
        help = "Package name of the generated Go file",
        long = "go-package",
        default_value = "main"
    )]
    go_package: String,
    #[arg(help = "The ELF file path. If with `use_btf`, should be the btf archive path")]
    file_path: String,
    #[arg(help = "Out file. If not given, print to stdout", short = 'o')]
    out_file: Option<String>,
}
fn main() -> anyhow::Result<()> {
    let args = Args::parse();
    let file_buf =
        std::fs::read(&args.file_path).with_context(|| anyhow!("Failed to read input file"))?;
    let elf_bin = if args.use_btf {
        create_elf_with_btf_section(&file_buf, true)
            .with_context(|| anyhow!("Failed to convert BTF into ELF"))?
    } else {
        file_buf
    };
    let elf = ElfFile::parse(&elf_bin).map_err(|e| anyhow!("Failed to parse ELF: {}", e))?;
    let btf = Btf::load(&elf).map_err(|e| anyhow!("Failed to parse BTF: {}", e))?;
    let generated_source = match args.lang {
        Lang::Go => generate_go_bindings(&btf, &args.go_package)
            .with_context(|| anyhow!("Failed to generate go code"))?,
        Lang::C => {
            generate_c_bindings(&btf).with_context(|| anyhow!("Failed to generate c code"))?
        }
        Lang::CJson => generate_c_json_bindings(&btf)
            .with_context(|| anyhow!("Failed to generate c-json code"))?,
        Lang::Rust => generate_bindgen_token_stream(&btf)
            .with_context(|| anyhow!("Failed to generate rust code"))?
            .to_string(),
    };
    let generated_source = if args.format && matches!(args.lang, Lang::Rust) {
        rustfmt_wrapper::rustfmt(generated_source)
            .with_context(|| anyhow!("Failed to format the code"))?
    } else {
        generated_source
    };
    if let Some(p) = args.out_file {
        std::fs::write(p, generated_source).with_context(|| anyhow!("Failed to write"))?;
    } else {
        print!("{}", generated_source);
    }
    Ok(())
}
