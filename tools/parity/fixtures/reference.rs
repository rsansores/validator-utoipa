// A reference that is the core itself, with no configuration: what CI runs
// the tool with, over the repository's own tests, so the tool keeps
// building and finds no difference.
use proc_macro::TokenStream;
use syn::ItemStruct;

pub(crate) enum Mode {
    Body,
    Params,
}

pub(crate) fn expand(input: ItemStruct, mode: Mode) -> syn::Result<TokenStream> {
    let target = match mode {
        Mode::Body => validator_utoipa_core::Target::Schema,
        Mode::Params => validator_utoipa_core::Target::Params,
    };
    validator_utoipa_core::try_expand(target, &validator_utoipa_core::Config::new(), input)
}
