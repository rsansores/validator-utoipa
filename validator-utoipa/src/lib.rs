//! Attribute macros that bridge [`validator`](https://docs.rs/validator)
//! (runtime validation) and [`utoipa`](https://docs.rs/utoipa) (OpenAPI
//! schema generation): a field's rules are written once, as
//! `#[validate(...)]`, and are both enforced and published.
//!
//! - [`macro@validated_schema`] on a JSON body: derives `validator::Validate`
//!   and `utoipa::ToSchema`, and mirrors each rule into the field's
//!   `#[schema(...)]`.
//! - [`macro@validated_params`] on query parameters: derives
//!   `validator::Validate` and `utoipa::IntoParams`, mirrors each rule into
//!   the field's `#[param(...)]`, and reads the struct from the query string.
//!
//! ```
//! use serde::Deserialize;
//! use validator_utoipa::validated_schema;
//!
//! #[validated_schema]
//! #[derive(Deserialize)]
//! pub struct CreateOrderRequest {
//!     /// The order's status.
//!     #[validate(length(min = 1, max = 50))]
//!     pub status: String,
//!
//!     /// How many litres, if known.
//!     #[validate(range(min = 0.0))]
//!     pub liters: Option<f64>,
//!
//!     /// Where the confirmation goes.
//!     #[validate(email)]
//!     pub contact_email: String,
//! }
//! ```
//!
//! An application whose request types hold wrapper types of its own
//! (`Patch<T>`, `Omittable<T>`, a page size) writes these two attributes in
//! its own proc-macro crate with
//! [`validator-utoipa-core`](https://docs.rs/validator-utoipa-core), which
//! takes the wrappers as configuration.
//!
//! Every rule the macros mirror, what they refuse and why, is in the
//! [README](https://github.com/rsansores/validator-utoipa/blob/main/README.md#what-is-published).

use proc_macro::TokenStream;
use validator_utoipa_core::{expand, Config, Target};

/// On a **JSON body**: derives `validator::Validate` and `utoipa::ToSchema`,
/// and mirrors every rule into the field's `#[schema(...)]`.
///
/// - `length` → `min_length` / `max_length` (`min_items` / `max_items` on a
///   `Vec`), `range` → `minimum` / `maximum`, `email` → `format = Email`,
///   `url` → `format = "uri"`.
/// - `#[pattern(r"^…$")]` → the pattern compiled for `validate` and
///   published, from one literal (the crate then needs `regex`).
/// - Refused: `Option<T>` with `#[validate(required)]`, `#[serde(flatten)]`,
///   `#[validate(regex(…))]` and a hand-written `pattern`.
///
/// Takes no arguments.
#[proc_macro_attribute]
pub fn validated_schema(attr: TokenStream, item: TokenStream) -> TokenStream {
    expand(Target::Schema, &Config::new(), attr.into(), item.into()).into()
}

/// On **query parameters**: derives `validator::Validate` and
/// `utoipa::IntoParams`, and mirrors every rule into the field's
/// `#[param(...)]`, as [`macro@validated_schema`] does into `#[schema(...)]`.
///
/// The struct is read from the query string —
/// `#[into_params(parameter_in = Query)]` — unless it writes an
/// `#[into_params(...)]` of its own.
///
/// Takes no arguments.
#[proc_macro_attribute]
pub fn validated_params(attr: TokenStream, item: TokenStream) -> TokenStream {
    expand(Target::Params, &Config::new(), attr.into(), item.into()).into()
}

/// The README's Rust blocks, compiled and run as doctests.
#[cfg(doctest)]
#[doc = include_str!("../../README.md")]
struct ReadmeDoctests;
