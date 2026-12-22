# validator-utoipa-core

The expansion behind [`validator-utoipa`](https://crates.io/crates/validator-utoipa)'s
`#[validated_schema]` and `#[validated_params]`, as a library a host's own
proc-macro crate calls.

`validator-utoipa` is the attribute ready to use: a field's `#[validate(...)]`
rules written once, enforced by the server and published in `openapi.json`.
This crate is for an application whose request types hold wrapper types of
its own — a tri-state `Patch<T>`, an `Omittable<T>`, a page size that carries
its default — which want the same attributes on every field that holds them.
A proc-macro crate cannot be configured, so the application describes each
wrapper once, as a `Wrapper` in a `Config`, and writes the two attributes in
its own proc-macro crate:

```toml
[lib]
proc-macro = true

[dependencies]
quote = "1.0"
validator-utoipa-core = "0.1"
```

```rust
use proc_macro2::TokenStream;
use quote::quote;
use validator_utoipa_core::{expand, Config, Published, Target, Wrapper};

fn config() -> Config {
    Config::new()
        // `pub name: Patch<String>`: absent, `null` or a value.
        .wrapper(
            Wrapper::new("Patch")
                .only(Target::Schema)
                .published_as(Published::OptionalPayload)
                .described("Absent leaves the value as it is; `null` clears it.")
                .serde_default(),
        )
        // `pub page_size: PageSize`: its own schema, and its bounds.
        .wrapper(
            Wrapper::new("PageSize")
                .only(Target::Params)
                .inline()
                .rule(quote!(range(min = ::my_app::PAGE_SIZE_MIN, max = ::my_app::PAGE_SIZE_MAX)))
                .serde_default(),
        )
}

// In the host's proc-macro crate, each behind `#[proc_macro_attribute]` and
// converted from and into `proc_macro::TokenStream`.
pub fn validated_schema(attr: TokenStream, item: TokenStream) -> TokenStream {
    expand(Target::Schema, &config(), attr, item)
}

pub fn validated_params(attr: TokenStream, item: TokenStream) -> TokenStream {
    expand(Target::Params, &config(), attr, item)
}
```

With `Config::new()` alone, `expand` is exactly `validator-utoipa`'s
attributes. What each rule publishes, what is refused, and what each
`Wrapper` option adds, in which order:
[the README of `validator-utoipa`](https://github.com/rsansores/validator-utoipa/blob/main/README.md#wrapper-types-of-your-own);
a whole application with three wrappers:
[`examples/wrappers`](https://github.com/rsansores/validator-utoipa/tree/main/examples/wrappers).

## License

Licensed under either of Apache License, Version 2.0
([LICENSE-APACHE](LICENSE-APACHE)) or MIT License
([LICENSE-MIT](LICENSE-MIT)), at your option.
