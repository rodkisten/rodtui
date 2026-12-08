//! Compila o parser C produzido pelo Tree-sitter.
use std::{path::Path, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=grammar/grammar.js");
    println!("cargo:rerun-if-changed=grammar/src/parser.c");

    // O parser gerado é um artefato de desenvolvimento. Enquanto ele não
    // estiver versionado, precisamos do CLI para produzi-lo.
    if !Path::new("grammar/src/parser.c").exists()
        || std::fs::metadata("grammar/grammar.js")
            .and_then(|m| m.modified())
            .ok()
            > std::fs::metadata("grammar/src/parser.c")
                .and_then(|m| m.modified())
                .ok()
    {
        let status = Command::new("tree-sitter")
            .arg("generate")
            .current_dir("grammar")
            .status()
            .expect("Install tree-sitter-cli before building RodLang");
        assert!(status.success(), "RodLang parser generation failed");
    }

    // cc encapsula a seleção do compilador C e a criação da biblioteca
    // estática que será ligada ao binário Rust.
    cc::Build::new()
        .include("grammar/src")
        .file("grammar/src/parser.c")
        .compile("tree-sitter-rodlang");
}
