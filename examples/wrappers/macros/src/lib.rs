//! The application's own `#[validated_schema]` and `#[validated_params]`:
//! `validator-utoipa`'s, plus what its wrapper types want on every field
//! that holds them. The types are `wrappers_example`'s.

use proc_macro::TokenStream;
use quote::quote;
use validator_utoipa_core::{expand, Config, Published, Target, Wrapper};

fn config() -> Config {
    Config::new()
        // An edit's field that may be left out, cleared with `null`, or set.
        .wrapper(
            Wrapper::new("Patch")
                .only(Target::Schema)
                .described(
                    "Absent leaves the stored value as it is; `null` clears it; a value \
                     replaces it.",
                )
                .published_as(Published::OptionalPayload)
                .serde_default(),
        )
        // An edit's field that may be left out, and never cleared.
        .wrapper(
            Wrapper::new("Omittable")
                .only(Target::Schema)
                .published_as(Published::Payload)
                .default_rule(quote!(nested))
                .serde_default(),
        )
        // Rows per page, its default carried by the type.
        .wrapper(
            Wrapper::new("PageSize")
                .only(Target::Params)
                .inline()
                .rule(quote!(range(
                    min = ::wrappers_example::PAGE_SIZE_MIN,
                    max = ::wrappers_example::PAGE_SIZE_MAX
                )))
                .serde_default(),
        )
        .refusal_note("see the application's API guide")
}

/// `validator_utoipa::validated_schema`, knowing the application's wrappers.
#[proc_macro_attribute]
pub fn validated_schema(attr: TokenStream, item: TokenStream) -> TokenStream {
    expand(Target::Schema, &config(), attr.into(), item.into()).into()
}

/// `validator_utoipa::validated_params`, knowing the application's wrappers.
#[proc_macro_attribute]
pub fn validated_params(attr: TokenStream, item: TokenStream) -> TokenStream {
    expand(Target::Params, &config(), attr.into(), item.into()).into()
}
