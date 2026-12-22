//! Brings in the two files a comparison is made with, named by the
//! environment:
//!
//! - `PARITY_REFERENCE`: a host's fork of the attributes' expansion, written
//!   as this crate's was before `validator-utoipa-core` — a module with
//!   `enum Mode { Body, Params }` and
//!   `fn expand(ItemStruct, Mode) -> syn::Result<proc_macro::TokenStream>`.
//!   `proc_macro` is read as `proc_macro2`, so it runs outside a macro.
//! - `PARITY_CONFIG`: a file with `fn config() -> validator_utoipa_core::Config`,
//!   the host's configuration.
use std::path::Path;

fn main() {
    let out = std::env::var("OUT_DIR").unwrap();
    for (var, file) in [
        ("PARITY_REFERENCE", "reference.rs"),
        ("PARITY_CONFIG", "config.rs"),
    ] {
        println!("cargo::rerun-if-env-changed={var}");
        let path = std::env::var(var).unwrap_or_else(|_| {
            panic!("{var} names the file to compare with; see tools/parity/build.rs")
        });
        println!("cargo::rerun-if-changed={path}");
        let source = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
        let source = source
            .replace("proc_macro::TokenStream", "proc_macro2::TokenStream")
            .replace("syn::parse(", "syn::parse2(");
        std::fs::write(Path::new(&out).join(file), source).unwrap();
    }
}
