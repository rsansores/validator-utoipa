//! # validator-utoipa
//!
//! Bridge between the [`validator`](https://crates.io/crates/validator)
//! crate (runtime DTO validation) and
//! [`utoipa`](https://crates.io/crates/utoipa) (OpenAPI schema generation).
//!
//! You write your `#[validate(...)]` rules once on a DTO field. The
//! attribute macros in this crate:
//!
//! 1. Auto-derive [`validator::Validate`] so the rule fires at runtime
//!    (typically via the
//!    [`actix-web-validator`](https://crates.io/crates/actix-web-validator)
//!    extractor or by calling `.validate()` directly).
//! 2. Auto-derive [`utoipa::ToSchema`] (or `IntoParams`) and mirror every
//!    supported rule into matching `#[schema(...)]` (or `#[param(...)]`)
//!    attributes so the constraint travels into `openapi.json` and on
//!    into any frontend Zod / Yup / TypeScript codegen.
//!
//! ## Example
//!
//! ```rust,ignore
//! use validator_utoipa::validated_schema;
//! use serde::Deserialize;
//!
//! #[validated_schema]
//! #[derive(Deserialize)]
//! pub struct CreateOrderRequest {
//!     #[validate(length(min = 1, max = 50))]
//!     pub status: String,
//!
//!     #[validate(range(min = 0.0))]
//!     pub liters: Option<f64>,
//!
//!     #[validate(email)]
//!     pub contact_email: String,
//! }
//! ```
//!
//! Expands to:
//!
//! ```rust,ignore
//! #[derive(::validator::Validate, ::utoipa::ToSchema)]
//! #[derive(Deserialize)]
//! pub struct CreateOrderRequest {
//!     #[validate(length(min = 1, max = 50))]
//!     #[schema(min_length = 1, max_length = 50)]
//!     pub status: String,
//!
//!     #[validate(range(min = 0.0))]
//!     #[schema(minimum = 0.0)]
//!     pub liters: Option<f64>,
//!
//!     #[validate(email)]
//!     #[schema(format = Email)]
//!     pub contact_email: String,
//! }
//! ```
//!
//! See the
//! [README](https://github.com/rsansores/validator-utoipa#readme)
//! for the full rule-mapping table and known limitations.

use proc_macro::TokenStream;
use syn::{parse_macro_input, ItemStruct};

mod validated_schema;

/// Attribute macro for **JSON body DTOs**.
///
/// Emits `#[derive(::validator::Validate, ::utoipa::ToSchema)]` on the
/// annotated struct and mirrors every supported `#[validate(...)]` rule
/// into a matching `#[schema(...)]` entry so the rule surfaces in the
/// generated OpenAPI schema.
///
/// Pair with [`validated_params`] when the DTO is consumed as query /
/// path parameters instead of a JSON body.
///
/// See the crate-level docs for the rule-mapping table.
#[proc_macro_attribute]
pub fn validated_schema(_attr: TokenStream, item: TokenStream) -> TokenStream {
    let input = parse_macro_input!(item as ItemStruct);
    validated_schema::expand(input, validated_schema::Mode::Body)
        .unwrap_or_else(|e| e.to_compile_error().into())
}

/// Attribute macro for **query / path parameter DTOs**.
///
/// Emits `#[derive(::validator::Validate, ::utoipa::IntoParams)]` on the
/// annotated struct and mirrors every supported `#[validate(...)]` rule
/// into a matching `#[param(...)]` entry. Same rule-mapping as
/// [`validated_schema`]; only the emitted derive and attribute name
/// differ (utoipa uses `#[param(...)]` for `IntoParams` fields and
/// `#[schema(...)]` for `ToSchema` fields).
#[proc_macro_attribute]
pub fn validated_params(_attr: TokenStream, item: TokenStream) -> TokenStream {
    let input = parse_macro_input!(item as ItemStruct);
    validated_schema::expand(input, validated_schema::Mode::Params)
        .unwrap_or_else(|e| e.to_compile_error().into())
}
