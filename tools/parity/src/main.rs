//! `parity <tree>...`: every struct under the trees annotated
//! `#[validated_schema]` or `#[validated_params]` (bare, or by a path ending
//! in either), expanded with the reference (`PARITY_REFERENCE`) and with
//! `validator-utoipa-core` under the host's configuration (`PARITY_CONFIG`);
//! each that expands otherwise, or is refused by one and not the other, is
//! printed with both expansions. Exits 1 when any differs.
//!
//! A host moving from a fork of the attributes to the crate runs it once
//! with its fork and its configuration, and reads every difference: none
//! means its OpenAPI document and its validation do not change. A struct an
//! attribute macro of the host's generates (a twin made by another
//! attribute) is not seen: it is compared only as written.

mod reference {
    include!(concat!(env!("OUT_DIR"), "/reference.rs"));
}

include!(concat!(env!("OUT_DIR"), "/config.rs"));

use std::path::{Path, PathBuf};
use syn::visit::Visit;
use validator_utoipa_core::Target;

fn attribute(attr: &syn::Attribute) -> Option<Target> {
    match attr.path().segments.last()?.ident.to_string().as_str() {
        "validated_schema" => Some(Target::Schema),
        "validated_params" => Some(Target::Params),
        _ => None,
    }
}

#[derive(Default)]
struct Annotated(Vec<syn::ItemStruct>);

impl<'ast> Visit<'ast> for Annotated {
    fn visit_item_struct(&mut self, item: &'ast syn::ItemStruct) {
        if item.attrs.iter().any(|a| attribute(a).is_some()) {
            self.0.push(item.clone());
        }
        syn::visit::visit_item_struct(self, item);
    }
}

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if path.is_dir() {
            if !name.starts_with('.') && !matches!(name.as_str(), "target" | "node_modules") {
                sources(&path, out);
            }
        } else if name.ends_with(".rs") {
            out.push(path);
        }
    }
}

fn pretty(tokens: proc_macro2::TokenStream) -> String {
    match syn::parse2::<syn::File>(tokens.clone()) {
        Ok(file) => prettyplease::unparse(&file),
        Err(_) => tokens.to_string(),
    }
}

fn main() {
    let trees: Vec<String> = std::env::args().skip(1).collect();
    assert!(!trees.is_empty(), "usage: parity <tree>...");
    let mut files = Vec::new();
    for tree in &trees {
        sources(Path::new(tree), &mut files);
    }
    files.sort();
    let config = config();
    let (mut compared, mut differ) = (0, 0);
    for file in files {
        let source = std::fs::read_to_string(&file).unwrap();
        let Ok(parsed) = syn::parse_file(&source) else {
            continue;
        };
        let mut annotated = Annotated::default();
        annotated.visit_file(&parsed);
        for mut item in annotated.0 {
            let at = item
                .attrs
                .iter()
                .position(|a| attribute(a).is_some())
                .unwrap();
            let target = attribute(&item.attrs.remove(at)).unwrap();
            let mode = match target {
                Target::Schema => reference::Mode::Body,
                _ => reference::Mode::Params,
            };
            let theirs = reference::expand(item.clone(), mode).map(pretty);
            let ours = validator_utoipa_core::try_expand(target, &config, item.clone()).map(pretty);
            compared += 1;
            let same = match (&theirs, &ours) {
                (Ok(a), Ok(b)) => a == b,
                (Err(a), Err(b)) => a.to_string() == b.to_string(),
                _ => false,
            };
            if !same {
                differ += 1;
                let show = |r: &syn::Result<String>| match r {
                    Ok(text) => text.clone(),
                    Err(e) => format!("refused: {e}\n"),
                };
                println!(
                    "== {} {}\n-- reference\n{}-- validator-utoipa-core\n{}",
                    file.display(),
                    item.ident,
                    show(&theirs),
                    show(&ours)
                );
            }
        }
    }
    println!("{compared} structs compared, {differ} expanded otherwise");
    std::process::exit(i32::from(differ > 0));
}
