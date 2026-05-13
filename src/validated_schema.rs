use proc_macro::TokenStream;
use proc_macro2::{Literal, TokenStream as TokenStream2};
use quote::quote;
use syn::{parse_quote, Attribute, Field, Fields, ItemStruct, Meta};

#[derive(Clone, Copy)]
pub(crate) enum Mode {
    Body,
    Params,
}

pub(crate) fn expand(mut input: ItemStruct, mode: Mode) -> syn::Result<TokenStream> {
    if let Fields::Named(ref mut fields) = input.fields {
        for field in &mut fields.named {
            mirror_validate_into_schema(field, mode)?;
        }
    }

    let extra_derive = match mode {
        Mode::Body => quote! {
            #[derive(::validator::Validate, ::utoipa::ToSchema)]
        },
        Mode::Params => quote! {
            #[derive(::validator::Validate, ::utoipa::IntoParams)]
        },
    };

    Ok(TokenStream::from(quote! {
        #extra_derive
        #input
    }))
}

#[derive(Default, Debug)]
struct Mirror {
    min_length: Option<u64>,
    max_length: Option<u64>,
    min_items: Option<u64>,
    max_items: Option<u64>,
    minimum: Option<TokenStream2>,
    maximum: Option<TokenStream2>,
    format: Option<FormatHint>,
}

#[derive(Debug, Clone, Copy)]
enum FormatHint {
    Email,
    Uri,
}

impl Mirror {
    fn is_empty(&self) -> bool {
        self.min_length.is_none()
            && self.max_length.is_none()
            && self.min_items.is_none()
            && self.max_items.is_none()
            && self.minimum.is_none()
            && self.maximum.is_none()
            && self.format.is_none()
    }

    fn into_attr(self, field: &Field, mode: Mode) -> Option<Attribute> {
        if self.is_empty() {
            return None;
        }
        let is_vec = type_is_vec(&field.ty);
        let mut parts: Vec<TokenStream2> = Vec::new();
        // `validate(length(...))` on Vec<T> → `min_items` / `max_items`.
        // On String → `min_length` / `max_length`.
        if is_vec {
            if let Some(v) = self.min_length {
                let lit = usize_literal(v);
                parts.push(quote! { min_items = #lit });
            }
            if let Some(v) = self.max_length {
                let lit = usize_literal(v);
                parts.push(quote! { max_items = #lit });
            }
        } else {
            if let Some(v) = self.min_length {
                let lit = usize_literal(v);
                parts.push(quote! { min_length = #lit });
            }
            if let Some(v) = self.max_length {
                let lit = usize_literal(v);
                parts.push(quote! { max_length = #lit });
            }
        }
        if let Some(v) = self.minimum {
            parts.push(quote! { minimum = #v });
        }
        if let Some(v) = self.maximum {
            parts.push(quote! { maximum = #v });
        }
        if let Some(f) = self.format {
            // utoipa's `format = …` parser takes either a known-format
            // ident (e.g. `Email`) or a string literal for unknown ones
            // (e.g. `"uri"`, which has no `KnownFormat` variant).
            match f {
                FormatHint::Email => parts.push(quote! { format = Email }),
                FormatHint::Uri => parts.push(quote! { format = "uri" }),
            }
            let _ = field; // span unused once we stopped emitting idents
        }
        if parts.is_empty() {
            return None;
        }
        match mode {
            Mode::Body => Some(parse_quote! { #[schema(#(#parts),*)] }),
            Mode::Params => Some(parse_quote! { #[param(#(#parts),*)] }),
        }
    }
}

fn mirror_validate_into_schema(field: &mut Field, mode: Mode) -> syn::Result<()> {
    // utoipa merges multiple #[schema(...)] attributes on a field, so a
    // hand-written one (e.g. `#[schema(pattern = "…")]` for a regex rule
    // whose path can't be statically read) co-exists with the macro's
    // mirrored entry. We always emit if there's anything to mirror.
    let mut mirror = Mirror::default();
    for attr in field.attrs.iter() {
        if !attr.path().is_ident("validate") {
            continue;
        }
        let Meta::List(list) = &attr.meta else {
            continue;
        };
        // The validator crate parses these as a comma-separated list of
        // sub-attributes. Walk that list manually so we don't rely on
        // validator's internal AST.
        list.parse_nested_meta(|meta| {
            let ident = meta
                .path
                .get_ident()
                .map(|i| i.to_string())
                .unwrap_or_default();
            match ident.as_str() {
                "length" => parse_length(&meta, &mut mirror)?,
                "range" => parse_range(&meta, &mut mirror)?,
                "email" => mirror.format = Some(FormatHint::Email),
                "url" => mirror.format = Some(FormatHint::Uri),
                // Rules with no JSON-Schema counterpart. We still need to
                // consume their bodies so the outer iterator advances to
                // the next rule (e.g. when `regex(path = …)` precedes
                // `length(…)` on the same field).
                _ => consume_rule_body(&meta),
            }
            Ok(())
        })?;
    }

    if let Some(attr) = mirror.into_attr(field, mode) {
        field.attrs.push(attr);
    }
    Ok(())
}

fn parse_length(meta: &syn::meta::ParseNestedMeta, m: &mut Mirror) -> syn::Result<()> {
    meta.parse_nested_meta(|sub| {
        let key = sub
            .path
            .get_ident()
            .map(|i| i.to_string())
            .unwrap_or_default();
        let value: syn::LitInt = sub.value()?.parse()?;
        let n: u64 = value.base10_parse()?;
        match key.as_str() {
            "min" => m.min_length = Some(n),
            "max" => m.max_length = Some(n),
            "equal" => {
                m.min_length = Some(n);
                m.max_length = Some(n);
            }
            _ => {}
        }
        Ok(())
    })
}

fn parse_range(meta: &syn::meta::ParseNestedMeta, m: &mut Mirror) -> syn::Result<()> {
    meta.parse_nested_meta(|sub| {
        let key = sub
            .path
            .get_ident()
            .map(|i| i.to_string())
            .unwrap_or_default();
        let value: syn::Expr = sub.value()?.parse()?;
        let tokens = quote! { #value };
        match key.as_str() {
            "min" => m.minimum = Some(tokens),
            "max" => m.maximum = Some(tokens),
            _ => {}
        }
        Ok(())
    })
}

fn type_is_vec(ty: &syn::Type) -> bool {
    if let syn::Type::Path(tp) = ty {
        if let Some(last) = tp.path.segments.last() {
            return last.ident == "Vec";
        }
    }
    false
}

fn usize_literal(v: u64) -> Literal {
    Literal::usize_unsuffixed(v as usize)
}

// Consume `(...)` or `= expr` after a rule name we don't mirror, so the
// outer `parse_nested_meta` iterator advances to the next entry. We can't
// descend with `parse_nested_meta` because validator bodies like
// `regex(path = *SLUG_RE)` contain non-meta exprs (deref).
fn consume_rule_body(meta: &syn::meta::ParseNestedMeta) {
    if meta.input.peek(syn::token::Paren) {
        // Parenthesized body — pull it as one token tree.
        let _: Result<proc_macro2::Group, _> = meta.input.parse();
    } else if meta.input.peek(syn::Token![=]) {
        let _: Result<syn::Token![=], _> = meta.input.parse();
        let _: Result<syn::Expr, _> = meta.input.parse();
    }
    // Bare ident form (e.g. `email`) — nothing to consume; the outer
    // iterator handles the trailing comma.
}
