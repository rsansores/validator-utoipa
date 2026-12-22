//! The expansion behind [`validator-utoipa`]'s `#[validated_schema]` and
//! `#[validated_params]`, as a library a host's own proc-macro crate calls.
//!
//! `validator-utoipa` is the attribute ready to use. This crate is for an
//! application whose request types hold wrapper types of its own — a
//! tri-state `Patch<T>`, an `Omittable<T>`, a page size that carries its
//! default — which want the same attributes on every field that holds them.
//! The application describes each wrapper once, as a [`Wrapper`] in a
//! [`Config`], and writes the two attributes in its own proc-macro crate:
//!
//! ```
//! use proc_macro2::TokenStream;
//! use quote::quote;
//! use validator_utoipa_core::{expand, Config, Published, Target, Wrapper};
//!
//! fn config() -> Config {
//!     Config::new()
//!         // `pub name: Patch<String>`: absent, `null` or a value.
//!         .wrapper(
//!             Wrapper::new("Patch")
//!                 .only(Target::Schema)
//!                 .published_as(Published::OptionalPayload)
//!                 .described("Absent leaves the value as it is; `null` clears it.")
//!                 .serde_default(),
//!         )
//!         // `pub page_size: PageSize`: its own schema, and a floor.
//!         .wrapper(
//!             Wrapper::new("PageSize")
//!                 .only(Target::Params)
//!                 .inline()
//!                 .rule(quote!(range(min = ::my_app::PAGE_SIZE_MIN, max = ::my_app::PAGE_SIZE_MAX)))
//!                 .serde_default(),
//!         )
//! }
//!
//! // In the host's proc-macro crate, each behind `#[proc_macro_attribute]`
//! // and converted from and into `proc_macro::TokenStream`:
//! pub fn validated_schema(attr: TokenStream, item: TokenStream) -> TokenStream {
//!     expand(Target::Schema, &config(), attr, item)
//! }
//!
//! pub fn validated_params(attr: TokenStream, item: TokenStream) -> TokenStream {
//!     expand(Target::Params, &config(), attr, item)
//! }
//!
//! let out = validated_schema(
//!     TokenStream::new(),
//!     quote! {
//!         #[derive(serde::Deserialize)]
//!         pub struct RenameRequest {
//!             /// The new name.
//!             #[validate(length(min = 1, max = 100))]
//!             pub name: Patch<String>,
//!         }
//!     },
//! );
//! assert!(out.to_string().contains("value_type = Option < String >"));
//! ```
//!
//! With [`Config::new`] alone, [`expand`] is exactly what `validator-utoipa`'s
//! attributes do. What the expansion does, rule by rule, is in the
//! [README](https://github.com/rsansores/validator-utoipa/blob/main/README.md#wrapper-types-of-your-own).
//!
//! [`validator-utoipa`]: https://docs.rs/validator-utoipa

use proc_macro2::{Literal, TokenStream};
use quote::{quote, ToTokens};
use syn::{parse_quote, Attribute, Field, Fields, ItemStruct, Meta};

/// What the annotated struct becomes: a JSON body's schema or a set of
/// query parameters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Target {
    /// `#[validated_schema]`: derives `utoipa::ToSchema`, and every rule is
    /// published in a field's `#[schema(...)]`.
    Schema,
    /// `#[validated_params]`: derives `utoipa::IntoParams`, every rule is
    /// published in a field's `#[param(...)]`, and the struct is read from the
    /// query string unless it says otherwise with an `#[into_params(...)]` of
    /// its own.
    Params,
}

impl Target {
    /// The field attribute utoipa reads for this target.
    fn field_attr(self) -> syn::Ident {
        match self {
            Target::Schema => parse_quote!(schema),
            Target::Params => parse_quote!(param),
        }
    }
}

/// How a wrapper field is published: what `value_type` it is given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Published {
    /// `value_type = T` for a `Wrapper<T>`: on the wire the field is a `T`,
    /// or absent, and never `null`.
    Payload,
    /// `value_type = Option<T>` for a `Wrapper<T>`: on the wire the field is
    /// a `T`, `null`, or absent.
    OptionalPayload,
}

/// A wrapper type of the host's, and the attributes every field holding it
/// is given.
///
/// A field holds the wrapper when the last segment of its type's path is the
/// wrapper's name — `Patch<T>`, `crate::patch::Patch<T>` and
/// `::my_app::Patch<T>` all hold `Patch`. A wrapper that is
/// [`published_as`](Self::published_as) its payload matches only when it is
/// written with a type argument, the payload; any other wrapper matches with
/// or without arguments.
///
/// What a wrapper adds, in this order, after the field's own rules are
/// mirrored into its schema (so none of these is mirrored):
///
/// 1. [`described`](Self::described): a last paragraph of the field's doc
///    comment, which utoipa publishes as its description;
/// 2. [`published_as`](Self::published_as): `#[schema(value_type = …)]`;
/// 3. [`inline`](Self::inline): `#[schema(inline)]`;
/// 4. [`rule`](Self::rule) or [`default_rule`](Self::default_rule):
///    `#[validate(…)]`;
/// 5. [`serde_default`](Self::serde_default): `#[serde(default)]`.
///
/// Under [`Target::Params`] the attribute is `#[param(…)]` rather than
/// `#[schema(…)]`.
#[derive(Clone, Debug)]
pub struct Wrapper {
    name: String,
    only: Option<Target>,
    description: Option<String>,
    published: Option<Published>,
    inline: bool,
    rule: Option<(TokenStream, RuleWhen)>,
    serde_default: bool,
}

#[derive(Clone, Copy, Debug)]
enum RuleWhen {
    Always,
    UnlessWritten,
}

impl Wrapper {
    /// A wrapper named `name`, the last segment of its path (`"Patch"`), that
    /// adds nothing yet, under either target.
    pub fn new(name: impl Into<String>) -> Self {
        Wrapper {
            name: name.into(),
            only: None,
            description: None,
            published: None,
            inline: false,
            rule: None,
            serde_default: false,
        }
    }

    /// Applies only under `target`; a field of the other target holding the
    /// wrapper is left as it is written.
    pub fn only(mut self, target: Target) -> Self {
        self.only = Some(target);
        self
    }

    /// Ends the field's published description with `paragraph`: a paragraph
    /// of its own, after a blank line, when the field has a doc comment; the
    /// whole description when it has none. For what the schema cannot say —
    /// that absent and `null` mean different things, say.
    pub fn described(mut self, paragraph: impl Into<String>) -> Self {
        self.description = Some(paragraph.into());
        self
    }

    /// Publishes the field as its payload, or as an optional payload, rather
    /// than as the wrapper: `#[schema(value_type = …)]`. utoipa would
    /// otherwise publish a `$ref` to a component named after the wrapper.
    pub fn published_as(mut self, published: Published) -> Self {
        self.published = Some(published);
        self
    }

    /// Inlines the wrapper's own schema in the field's: `#[schema(inline)]`.
    /// For a wrapper that publishes a schema of its own, which differs from
    /// field to field (a default carried in a const generic), so that no one
    /// component could name it.
    pub fn inline(mut self) -> Self {
        self.inline = true;
        self
    }

    /// Adds `#[validate(rule)]` to every field holding the wrapper — `rule`
    /// being what goes between the parentheses, as
    /// `quote!(range(min = ::my_app::PAGE_SIZE_MIN))`. The rule is
    /// enforced, not published: the wrapper's schema says it, if anything
    /// does.
    pub fn rule(mut self, rule: TokenStream) -> Self {
        self.rule = Some((rule, RuleWhen::Always));
        self
    }

    /// Adds `#[validate(rule)]` to a field holding the wrapper that writes
    /// no `#[validate(...)]` of its own (a `#[pattern]` counts as one). For
    /// `nested`, say: a value sent is held to its own rules, unless the field
    /// says which rules hold it.
    pub fn default_rule(mut self, rule: TokenStream) -> Self {
        self.rule = Some((rule, RuleWhen::UnlessWritten));
        self
    }

    /// Adds `#[serde(default)]`, unless the field writes a `default` of its
    /// own: an absent key is the wrapper's `Default`. utoipa then publishes
    /// the field as not required.
    pub fn serde_default(mut self) -> Self {
        self.serde_default = true;
        self
    }

    fn applies(&self, target: Target, ty: &syn::Type) -> Option<Option<syn::Type>> {
        if self.only.is_some_and(|only| only != target) {
            return None;
        }
        let syn::Type::Path(tp) = ty else { return None };
        let last = tp.path.segments.last()?;
        if last.ident != self.name {
            return None;
        }
        if self.published.is_none() {
            return Some(None);
        }
        let syn::PathArguments::AngleBracketed(args) = &last.arguments else {
            return None;
        };
        let payload = args.args.iter().find_map(|a| match a {
            syn::GenericArgument::Type(t) => Some(t.clone()),
            _ => None,
        })?;
        Some(Some(payload))
    }

    fn apply(&self, field: &mut Field, target: Target) {
        let Some(payload) = self.applies(target, &field.ty) else {
            return;
        };
        let attr = target.field_attr();
        if let Some(paragraph) = &self.description {
            if !doc_text(field).is_empty() {
                field.attrs.push(parse_quote! { #[doc = ""] });
            }
            // Each line as `///` writes it, after a space: utoipa strips the
            // indentation every line shares, and no more.
            for line in paragraph.lines() {
                let line = if line.is_empty() {
                    String::new()
                } else {
                    format!(" {line}")
                };
                field.attrs.push(parse_quote! { #[doc = #line] });
            }
        }
        if let (Some(published), Some(payload)) = (self.published, payload) {
            field.attrs.push(match published {
                Published::Payload => parse_quote! { #[#attr(value_type = #payload)] },
                Published::OptionalPayload => {
                    parse_quote! { #[#attr(value_type = Option<#payload>)] }
                }
            });
        }
        if self.inline {
            field.attrs.push(parse_quote! { #[#attr(inline)] });
        }
        if let Some((rule, when)) = &self.rule {
            let written = field.attrs.iter().any(|a| a.path().is_ident("validate"));
            if matches!(when, RuleWhen::Always) || !written {
                field.attrs.push(parse_quote! { #[validate(#rule)] });
            }
        }
        if self.serde_default && !has_nested_word(field, "serde", "default") {
            field.attrs.push(parse_quote! { #[serde(default)] });
        }
    }
}

/// What a host's attributes know beyond the rules: its wrapper types, and a
/// note its refusals end with.
///
/// [`Config::new`] knows nothing beyond the rules, and is what
/// `validator-utoipa`'s own attributes expand with.
#[derive(Clone, Debug, Default)]
pub struct Config {
    wrappers: Vec<Wrapper>,
    refusal_note: Option<String>,
}

impl Config {
    /// No wrappers, and refusals that end with no note.
    pub fn new() -> Self {
        Config::default()
    }

    /// Gives every field holding `wrapper` its attributes. A field holds at
    /// most one wrapper; when two share a name, the first given applies.
    pub fn wrapper(mut self, wrapper: Wrapper) -> Self {
        self.wrappers.push(wrapper);
        self
    }

    /// Ends every refusal that is a rule of the expansion — a required
    /// `Option`, a flattened part, a pattern written in halves — with
    /// ` (note)`: where the host explains the rule (`"see docs/api.md"`).
    pub fn refusal_note(mut self, note: impl Into<String>) -> Self {
        self.refusal_note = Some(note.into());
        self
    }

    fn refusal(&self, message: &str) -> String {
        match &self.refusal_note {
            Some(note) => format!("{message} ({note})"),
            None => message.to_string(),
        }
    }
}

/// The attribute's expansion: `attr` its arguments (it takes none), `item`
/// the struct it annotates. A struct the expansion refuses, or arguments,
/// expand to the `compile_error!` that says why.
pub fn expand(
    target: Target,
    config: &Config,
    attr: TokenStream,
    item: TokenStream,
) -> TokenStream {
    if let Some(first) = attr.into_iter().next() {
        return syn::Error::new_spanned(first, "the attribute takes no arguments")
            .to_compile_error();
    }
    syn::parse2::<ItemStruct>(item)
        .and_then(|input| try_expand(target, config, input))
        .unwrap_or_else(|e| e.to_compile_error())
}

/// The expansion of a struct already parsed, or the refusal that stops it.
pub fn try_expand(
    target: Target,
    config: &Config,
    mut input: ItemStruct,
) -> syn::Result<TokenStream> {
    if let Fields::Named(ref mut fields) = input.fields {
        for field in &mut fields.named {
            refuse_optional_required(field, config)?;
            refuse_flatten(field, config)?;
            refuse_unpaired_pattern(field, config)?;
            apply_pattern(field, target, config)?;
            mirror_validate_into_schema(field, target, config)?;
            for wrapper in &config.wrappers {
                if wrapper.applies(target, &field.ty).is_some() {
                    wrapper.apply(field, target);
                    break;
                }
            }
        }
    }

    // A params struct is read from the query string, and says so itself rather
    // than leaving utoipa to infer it from the extractor wrapping it in the
    // handler — which it recognises by name, and so not at all for an
    // extractor of the application's own.
    if target == Target::Params
        && !input
            .attrs
            .iter()
            .any(|attr| attr.path().is_ident("into_params"))
    {
        input
            .attrs
            .push(parse_quote! { #[into_params(parameter_in = Query)] });
    }

    let extra_derive = match target {
        Target::Schema => quote! {
            #[derive(::validator::Validate, ::utoipa::ToSchema)]
        },
        Target::Params => quote! {
            #[derive(::validator::Validate, ::utoipa::IntoParams)]
        },
    };

    Ok(quote! {
        #extra_derive
        #input
    })
}

/// `Option<T>` + `#[validate(required)]` publishes a field optional and
/// refuses it absent — the schema says one thing and the server another. A
/// plain `T` is refused by serde when it is missing or `null`, which is the
/// same answer from the type.
fn refuse_optional_required(field: &Field, config: &Config) -> syn::Result<()> {
    let optional = matches!(&field.ty, syn::Type::Path(tp)
        if tp.path.segments.last().is_some_and(|last| last.ident == "Option"));
    if optional && has_nested_word(field, "validate", "required") {
        return Err(syn::Error::new_spanned(
            &field.ty,
            config.refusal(
                "a required field is a plain `T`, not `Option<T>` with `#[validate(required)]`: \
                 the schema would publish it optional while the server refuses it absent. serde \
                 refuses a plain field that is missing or `null`",
            ),
        ));
    }
    Ok(())
}

/// A flattened part's fields sit beside the body's own on the wire, but serde
/// reads them out of a buffer that has forgotten where they were: a field
/// inside it that is missing or of the wrong type is refused with no path, and
/// no form can bind the refusal.
fn refuse_flatten(field: &Field, config: &Config) -> syn::Result<()> {
    match field
        .attrs
        .iter()
        .find(|attr| attr.path().is_ident("serde") && attr_has_word(attr, "flatten"))
    {
        Some(attr) => Err(syn::Error::new_spanned(
            attr,
            config.refusal(
                "a request type cannot `#[serde(flatten)]` a part: a field inside it refused by \
                 serde names no path. Write the fields out, or nest the part under a field of \
                 its own",
            ),
        )),
        None => Ok(()),
    }
}

/// Whether one of the field's `#[attr(...)]` lists holds the bare `word`.
fn has_nested_word(field: &Field, attr: &str, word: &str) -> bool {
    field
        .attrs
        .iter()
        .any(|a| a.path().is_ident(attr) && attr_has_word(a, word))
}

/// Whether the `#[…(...)]` list holds `word`, bare or with a body.
fn attr_has_word(attr: &Attribute, word: &str) -> bool {
    let mut found = false;
    let _ = attr.parse_nested_meta(|meta| {
        if meta.path.is_ident(word) {
            found = true;
        }
        consume_rule_body(&meta);
        Ok(())
    });
    found
}

/// A pattern enforced and a pattern published are one literal, written once
/// as `#[pattern(r"…")]`. Either half alone is the drift the attribute exists
/// to prevent: a rule the specification hides, or a promise nothing keeps.
fn refuse_unpaired_pattern(field: &Field, config: &Config) -> syn::Result<()> {
    for attr in &field.attrs {
        let half = if attr.path().is_ident("validate") && attr_has_word(attr, "regex") {
            "`#[validate(regex(…))]`"
        } else if (attr.path().is_ident("schema") || attr.path().is_ident("param"))
            && attr_has_word(attr, "pattern")
        {
            "a hand-written `pattern`"
        } else {
            continue;
        };
        return Err(syn::Error::new_spanned(
            attr,
            config.refusal(&format!(
                "{half} keeps the enforced and the published pattern apart. Write the \
                 pattern once, as `#[pattern(r\"^…$\")]`: it is compiled for validation and \
                 published as the same literal"
            )),
        ));
    }
    Ok(())
}

/// `#[pattern(r"…")]` → the `validate` rule over a regex compiled once from
/// the literal, and the published `pattern`, the same literal. The regex is a
/// `static` inside the rule's own expression, so it names nothing beside the
/// struct and no two patterns can clash.
fn apply_pattern(field: &mut Field, target: Target, config: &Config) -> syn::Result<()> {
    let Some(at) = field
        .attrs
        .iter()
        .position(|a| a.path().is_ident("pattern"))
    else {
        return Ok(());
    };
    let attr = field.attrs.remove(at);
    let pattern: syn::LitStr = attr.parse_args()?;
    let ast = regex_syntax::ast::parse::Parser::new()
        .parse(&pattern.value())
        .map_err(|e| syn::Error::new_spanned(&pattern, format!("not a valid pattern: {e}")))?;
    if let Err(e) =
        regex_syntax::hir::translate::Translator::new().translate(&pattern.value(), &ast)
    {
        return Err(syn::Error::new_spanned(
            &pattern,
            format!("not a valid pattern: {e}"),
        ));
    }
    if let Err(construct) = regex_syntax::ast::visit(&ast, Portable(&pattern.value())) {
        return Err(syn::Error::new_spanned(
            &pattern,
            config.refusal(&format!(
                "{construct} is not read alike by Rust's regex, which enforces the pattern, and \
                 by ECMA-262, which JSON Schema and the clients generated from it read the \
                 published pattern with. Write it with constructs both read alike"
            )),
        ));
    }
    field.attrs.push(parse_quote! {
        #[validate(regex(path = *{
            static PATTERN: ::std::sync::LazyLock<::regex::Regex> =
                ::std::sync::LazyLock::new(|| ::regex::Regex::new(#pattern).expect(#pattern));
            &PATTERN
        }))]
    });
    let attr = target.field_attr();
    field
        .attrs
        .push(parse_quote! { #[#attr(pattern = #pattern)] });
    Ok(())
}

/// Finds the first construct of a pattern that is not on the list of those
/// Rust's regex and ECMA-262 (with the `u` flag, Unicode semantics, as JSON
/// Schema reads a pattern) provably read alike. An allow-list: a construct
/// nobody thought of is refused, not published.
///
/// Read alike: literal characters, and the escapes both define the same
/// (`\t` `\n` `\v` `\f` `\r`, `\xHH`, `\uHHHH`, and `\` before a character
/// ECMA-262 lets be escaped); bracketed classes of those and of ranges
/// between them; `^` and `$`; groups, `(?:…)` and `(?<name>…)`;
/// alternation; and the repetitions `?` `*` `+` `{n}` `{n,}` `{n,m}`, lazy or
/// not.
struct Portable<'a>(&'a str);

/// The characters ECMA-262 lets be escaped under the `u` flag (its
/// SyntaxCharacter, and `/`), outside a class. Inside one, `-` too.
const ECMA_ESCAPABLE: &str = r"^$\.*+?()[]{}|/";

impl Portable<'_> {
    fn text(&self, span: &regex_syntax::ast::Span) -> String {
        format!("`{}`", &self.0[span.start.offset..span.end.offset])
    }

    fn literal(&self, lit: &regex_syntax::ast::Literal, in_class: bool) -> Result<(), String> {
        use regex_syntax::ast::{HexLiteralKind, LiteralKind, SpecialLiteralKind};
        let alike = match &lit.kind {
            LiteralKind::Verbatim => !matches!(lit.c, ']' | '{' | '}'),
            LiteralKind::Meta | LiteralKind::Superfluous => {
                ECMA_ESCAPABLE.contains(lit.c) || (in_class && lit.c == '-')
            }
            LiteralKind::HexFixed(HexLiteralKind::X | HexLiteralKind::UnicodeShort) => true,
            LiteralKind::Special(
                SpecialLiteralKind::Tab
                | SpecialLiteralKind::LineFeed
                | SpecialLiteralKind::VerticalTab
                | SpecialLiteralKind::FormFeed
                | SpecialLiteralKind::CarriageReturn,
            ) => true,
            _ => false,
        };
        if alike {
            return Ok(());
        }
        Err(match &lit.kind {
            LiteralKind::Verbatim => format!(
                "the bare {} (ECMA-262 reads it as syntax: escape it)",
                self.text(&lit.span)
            ),
            _ => format!("the escape {}", self.text(&lit.span)),
        })
    }

    fn perl(&self, class: &regex_syntax::ast::ClassPerl) -> String {
        use regex_syntax::ast::ClassPerlKind;
        let hint = match class.kind {
            ClassPerlKind::Space => {
                "Rust's also matches U+0085, ECMA-262's U+FEFF: write the \
                 whitespace you mean as a class, as `[ \\t\\n\\r]`"
            }
            ClassPerlKind::Digit | ClassPerlKind::Word => {
                "Unicode in Rust, ASCII in ECMA-262: write the class out, as `[0-9]`"
            }
        };
        format!("{} ({hint})", self.text(&class.span))
    }
}

impl regex_syntax::ast::Visitor for Portable<'_> {
    type Output = ();
    type Err = String;

    fn finish(self) -> Result<(), String> {
        Ok(())
    }

    fn visit_pre(&mut self, ast: &regex_syntax::ast::Ast) -> Result<(), String> {
        use regex_syntax::ast::{AssertionKind, Ast, GroupKind};
        match ast {
            Ast::Empty(_) | Ast::Concat(_) | Ast::Alternation(_) | Ast::ClassBracketed(_) => Ok(()),
            Ast::Literal(lit) => self.literal(lit, false),
            Ast::Assertion(assertion)
                if matches!(
                    assertion.kind,
                    AssertionKind::StartLine | AssertionKind::EndLine
                ) =>
            {
                Ok(())
            }
            Ast::Assertion(assertion) => Err(format!(
                "the assertion {} ({})",
                self.text(&assertion.span),
                match assertion.kind {
                    AssertionKind::WordBoundary | AssertionKind::NotWordBoundary => {
                        "a Unicode word boundary in Rust, an ASCII one in ECMA-262"
                    }
                    _ => "ECMA-262 has no such assertion",
                }
            )),
            Ast::Repetition(rep) => match &*rep.ast {
                Ast::Repetition(_) | Ast::Assertion(_) | Ast::Empty(_) => Err(format!(
                    "the repetition {} of no single character or group",
                    self.text(&rep.span)
                )),
                _ if self.0[rep.op.span.start.offset..rep.op.span.end.offset]
                    .contains(char::is_whitespace) =>
                {
                    Err(format!(
                        "the repetition {} with blanks inside (ECMA-262 does not read it as a \
                         repetition: write `{{n,m}}` without them)",
                        self.text(&rep.op.span)
                    ))
                }
                _ => Ok(()),
            },
            Ast::Group(group) => match &group.kind {
                GroupKind::CaptureIndex(_) => Ok(()),
                GroupKind::NonCapturing(flags) if flags.items.is_empty() => Ok(()),
                GroupKind::NonCapturing(flags) => {
                    Err(format!("the inline flags {}", self.text(&flags.span)))
                }
                GroupKind::CaptureName {
                    starts_with_p: false,
                    name,
                } if is_identifier(&name.name) => Ok(()),
                GroupKind::CaptureName { .. } => Err(format!(
                    "the named group {} (ECMA-262 writes `(?<name>…)`, the name an identifier)",
                    self.text(&group.span)
                )),
            },
            Ast::ClassPerl(class) => Err(self.perl(class)),
            Ast::Dot(span) => Err(format!(
                "{} (Rust's matches `\\r`, U+2028 and U+2029, ECMA-262's does not: write \
                 the class you mean, as `[^\\n]`)",
                self.text(span)
            )),
            Ast::Flags(set) => Err(format!("the inline flags {}", self.text(&set.span))),
            Ast::ClassUnicode(class) => {
                Err(format!("the Unicode class {}", self.text(&class.span)))
            }
        }
    }

    fn visit_class_set_item_pre(
        &mut self,
        item: &regex_syntax::ast::ClassSetItem,
    ) -> Result<(), String> {
        use regex_syntax::ast::ClassSetItem;
        match item {
            ClassSetItem::Empty(_) | ClassSetItem::Union(_) => Ok(()),
            ClassSetItem::Literal(lit) => self.literal(lit, true),
            ClassSetItem::Range(range) => {
                self.literal(&range.start, true)?;
                self.literal(&range.end, true)
            }
            ClassSetItem::Perl(class) => Err(self.perl(class)),
            ClassSetItem::Bracketed(class) => {
                Err(format!("the nested class {}", self.text(&class.span)))
            }
            ClassSetItem::Unicode(class) => {
                Err(format!("the Unicode class {}", self.text(&class.span)))
            }
            ClassSetItem::Ascii(class) => {
                Err(format!("the POSIX class {}", self.text(&class.span)))
            }
        }
    }

    fn visit_class_set_binary_op_pre(
        &mut self,
        op: &regex_syntax::ast::ClassSetBinaryOp,
    ) -> Result<(), String> {
        Err(format!("the class operation {}", self.text(&op.span)))
    }
}

/// An ECMA-262 group name both dialects accept: an ASCII identifier.
fn is_identifier(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

#[derive(Default, Debug)]
struct Mirror {
    min_length: Option<u64>,
    max_length: Option<u64>,
    minimum: Option<TokenStream>,
    maximum: Option<TokenStream>,
    exclusive_minimum: Option<TokenStream>,
    exclusive_maximum: Option<TokenStream>,
    format: Option<FormatHint>,
}

/// What a `length` rule counts in the value the field is published as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Counted {
    /// A sequence's items: `min_items` / `max_items`.
    Items,
    /// A map's entries, which utoipa cannot bound on a field: not published.
    Entries,
    /// Text's characters: `min_length` / `max_length`.
    Characters,
}

/// The sequences validator's `length` counts the items of, and utoipa
/// publishes as an array.
const SEQUENCES: &[&str] = &[
    "Vec",
    "VecDeque",
    "LinkedList",
    "HashSet",
    "BTreeSet",
    "IndexSet",
];

/// What validator's `length` and utoipa both see through to the first type
/// argument.
const SEE_THROUGH: &[&str] = &["Option", "Box", "Rc", "Arc", "Cow"];

/// The maps validator's `length` counts the entries of.
const MAPS: &[&str] = &["HashMap", "BTreeMap", "IndexMap"];

/// What `length` counts on a field of type `ty`, read off the type it is
/// published as: through `Option`, `Box`, `Rc`, `Arc`, `Cow`, references, and
/// a wrapper's payload.
fn counted(ty: &syn::Type, target: Target, config: &Config) -> Counted {
    let mut ty = ty.clone();
    loop {
        ty = match ty {
            syn::Type::Array(_) | syn::Type::Slice(_) => return Counted::Items,
            syn::Type::Reference(r) => *r.elem,
            syn::Type::Paren(p) => *p.elem,
            syn::Type::Group(g) => *g.elem,
            syn::Type::Path(ref tp) => {
                let Some(last) = tp.path.segments.last() else {
                    return Counted::Characters;
                };
                let name = last.ident.to_string();
                if SEQUENCES.contains(&name.as_str()) {
                    return Counted::Items;
                }
                if MAPS.contains(&name.as_str()) {
                    return Counted::Entries;
                }
                let payload = if SEE_THROUGH.contains(&name.as_str()) {
                    first_type_argument(last)
                } else {
                    config
                        .wrappers
                        .iter()
                        .find_map(|w| w.applies(target, &ty))
                        .flatten()
                };
                match payload {
                    Some(payload) => payload,
                    None => return Counted::Characters,
                }
            }
            _ => return Counted::Characters,
        };
    }
}

/// The first type argument of `Name<T, …>`.
fn first_type_argument(segment: &syn::PathSegment) -> Option<syn::Type> {
    let syn::PathArguments::AngleBracketed(args) = &segment.arguments else {
        return None;
    };
    args.args.iter().find_map(|a| match a {
        syn::GenericArgument::Type(t) => Some(t.clone()),
        _ => None,
    })
}

#[derive(Debug, Clone, Copy)]
enum FormatHint {
    Email,
    Uri,
}

impl Mirror {
    fn into_attr(
        self,
        field: &Field,
        target: Target,
        config: &Config,
    ) -> syn::Result<Option<Attribute>> {
        let mut parts: Vec<(&str, TokenStream)> = Vec::new();
        let keys = match counted(&field.ty, target, config) {
            Counted::Items => Some(("min_items", "max_items")),
            Counted::Characters => Some(("min_length", "max_length")),
            Counted::Entries => None,
        };
        if let Some((min_key, max_key)) = keys {
            if let Some(v) = self.min_length {
                parts.push((min_key, Literal::u64_unsuffixed(v).into_token_stream()));
            }
            if let Some(v) = self.max_length {
                parts.push((max_key, Literal::u64_unsuffixed(v).into_token_stream()));
            }
        }
        let bounds = [
            ("minimum", self.minimum),
            ("maximum", self.maximum),
            ("exclusive_minimum", self.exclusive_minimum),
            ("exclusive_maximum", self.exclusive_maximum),
        ];
        parts.extend(bounds.into_iter().filter_map(|(k, v)| v.map(|v| (k, v))));
        // utoipa's `format = …` takes a known-format ident (`Email`) or a
        // string literal for any other (`"uri"` has no `KnownFormat`).
        match self.format {
            Some(FormatHint::Email) => parts.push(("format", quote!(Email))),
            Some(FormatHint::Uri) => parts.push(("format", quote!("uri"))),
            None => {}
        }
        // A key the field already publishes by hand is not published twice —
        // utoipa refuses a key given twice — and must say what the rule says.
        let attr = target.field_attr();
        let written = hand_written(field, &attr);
        let mut kept = Vec::new();
        for (key, value) in parts {
            match written.iter().find(|(k, _)| k == key) {
                None => {
                    let key = syn::Ident::new(key, proc_macro2::Span::call_site());
                    kept.push(quote! { #key = #value });
                }
                Some((_, hand)) if same_value(hand, &value) => {}
                Some((_, hand)) => {
                    return Err(syn::Error::new_spanned(
                        hand,
                        config.refusal(&format!(
                            "`{key} = {hand}` written by hand publishes another bound than the \
                             rule enforces, `{value}`. Leave it to the rule"
                        )),
                    ))
                }
            }
        }
        if kept.is_empty() {
            return Ok(None);
        }
        Ok(Some(parse_quote! { #[#attr(#(#kept),*)] }))
    }
}

/// Every `key = value` (and bare `key`) the field's `#[schema(...)]` or
/// `#[param(...)]` attributes write.
fn hand_written(field: &Field, attr: &syn::Ident) -> Vec<(String, TokenStream)> {
    let mut written = Vec::new();
    for a in field.attrs.iter().filter(|a| a.path().is_ident(attr)) {
        let _ = a.parse_nested_meta(|meta| {
            let key = meta
                .path
                .get_ident()
                .map(|i| i.to_string())
                .unwrap_or_default();
            if meta.input.peek(syn::Token![=]) {
                let _: syn::Token![=] = meta.input.parse()?;
                written.push((key, value_tokens(meta.input)?));
            } else {
                consume_rule_body(&meta);
                written.push((key, TokenStream::new()));
            }
            Ok(())
        });
    }
    written
}

/// The tokens of a value, up to the comma that ends it: a type
/// (`value_type = HashMap<String, i32>`), which is no expression, included.
fn value_tokens(input: syn::parse::ParseStream) -> syn::Result<TokenStream> {
    input.step(|cursor| {
        let mut rest = *cursor;
        let mut value = TokenStream::new();
        let mut depth = 0usize;
        while let Some((tt, next)) = rest.token_tree() {
            if let proc_macro2::TokenTree::Punct(p) = &tt {
                match p.as_char() {
                    ',' if depth == 0 => break,
                    '<' => depth += 1,
                    '>' => depth = depth.saturating_sub(1),
                    _ => {}
                }
            }
            value.extend([tt]);
            rest = next;
        }
        Ok((value, rest))
    })
}

/// Whether two values say the same: the same number however written
/// (separators and a type suffix aside), or the same tokens. Two integers
/// are compared exactly; a float, as a float.
fn same_value(a: &TokenStream, b: &TokenStream) -> bool {
    match (number(a), number(b)) {
        (Some(Number::Int(x)), Some(Number::Int(y))) => x == y,
        (Some(x), Some(y)) => x.as_f64() == y.as_f64(),
        _ => a.to_string() == b.to_string(),
    }
}

/// A literal number, with its sign.
#[derive(Debug, Clone, Copy)]
enum Number {
    Int(i128),
    Float(f64),
}

impl Number {
    fn as_f64(self) -> f64 {
        match self {
            Number::Int(i) => i as f64,
            Number::Float(f) => f,
        }
    }
}

/// The number a literal value says: `3`, `3u32`, `-1_000.5`.
fn number(value: &TokenStream) -> Option<Number> {
    let parse = |input: syn::parse::ParseStream| {
        let negative = input.parse::<Option<syn::Token![-]>>()?.is_some();
        let n = match input.parse::<syn::Lit>()? {
            syn::Lit::Int(i) => {
                let n = i.base10_parse::<i128>()?;
                Number::Int(if negative { -n } else { n })
            }
            syn::Lit::Float(f) => {
                let n = f.base10_parse::<f64>()?;
                Number::Float(if negative { -n } else { n })
            }
            other => return Err(syn::Error::new_spanned(other, "not a number")),
        };
        Ok(n)
    };
    syn::parse::Parser::parse2(parse, value.clone()).ok()
}

fn mirror_validate_into_schema(
    field: &mut Field,
    target: Target,
    config: &Config,
) -> syn::Result<()> {
    // utoipa merges several `#[schema(...)]` on one field, so one written by
    // hand co-exists with the mirrored one, as long as no key is in both.
    let mut mirror = Mirror::default();
    for attr in field.attrs.iter() {
        if !attr.path().is_ident("validate") {
            continue;
        }
        let Meta::List(list) = &attr.meta else {
            continue;
        };
        // validator reads these as a comma-separated list of rules; walk it
        // here rather than lean on validator's own AST.
        list.parse_nested_meta(|meta| {
            let ident = meta
                .path
                .get_ident()
                .map(|i| i.to_string())
                .unwrap_or_default();
            match ident.as_str() {
                "length" => parse_length(&meta, &mut mirror, config)?,
                "range" => parse_range(&meta, &mut mirror, config)?,
                "email" => mirror.format = Some(FormatHint::Email),
                "url" => mirror.format = Some(FormatHint::Uri),
                // A rule with no JSON Schema counterpart: its body is
                // consumed so that the rules after it are read.
                _ => consume_rule_body(&meta),
            }
            Ok(())
        })?;
    }

    if let Some(attr) = mirror.into_attr(field, target, config)? {
        field.attrs.push(attr);
    }
    Ok(())
}

fn parse_length(
    meta: &syn::meta::ParseNestedMeta,
    m: &mut Mirror,
    config: &Config,
) -> syn::Result<()> {
    meta.parse_nested_meta(|sub| {
        let key = sub
            .path
            .get_ident()
            .map(|i| i.to_string())
            .unwrap_or_default();
        // The code or message a refusal answers is validation-only: it has no
        // JSON Schema counterpart.
        if matches!(key.as_str(), "code" | "message") {
            sub.value()?.parse::<syn::LitStr>()?;
            return Ok(());
        }
        let value: syn::Expr = sub.value()?.parse()?;
        let syn::Expr::Lit(syn::ExprLit {
            lit: syn::Lit::Int(int),
            ..
        }) = &value
        else {
            return Err(not_a_literal(&key, &value, config));
        };
        let n: u64 = int.base10_parse()?;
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

fn parse_range(
    meta: &syn::meta::ParseNestedMeta,
    m: &mut Mirror,
    config: &Config,
) -> syn::Result<()> {
    meta.parse_nested_meta(|sub| {
        let key = sub
            .path
            .get_ident()
            .map(|i| i.to_string())
            .unwrap_or_default();
        if matches!(key.as_str(), "code" | "message") {
            sub.value()?.parse::<syn::LitStr>()?;
            return Ok(());
        }
        let value: syn::Expr = sub.value()?.parse()?;
        if !is_number(&value) {
            return Err(not_a_literal(&key, &value, config));
        }
        let bound = Some(value.to_token_stream());
        match key.as_str() {
            "min" => m.minimum = bound,
            "max" => m.maximum = bound,
            "exclusive_min" => m.exclusive_minimum = bound,
            "exclusive_max" => m.exclusive_maximum = bound,
            _ => {}
        }
        Ok(())
    })
}

/// A number written out, negative or not: the only bound utoipa publishes.
fn is_number(value: &syn::Expr) -> bool {
    match value {
        syn::Expr::Lit(syn::ExprLit {
            lit: syn::Lit::Int(_) | syn::Lit::Float(_),
            ..
        }) => true,
        syn::Expr::Unary(syn::ExprUnary {
            op: syn::UnOp::Neg(_),
            expr,
            ..
        }) => matches!(
            &**expr,
            syn::Expr::Lit(syn::ExprLit {
                lit: syn::Lit::Int(_) | syn::Lit::Float(_),
                ..
            })
        ),
        _ => false,
    }
}

/// A bound utoipa cannot publish: it reads a number written out, and from
/// anything else takes the next number it finds, or none.
fn not_a_literal(key: &str, value: &syn::Expr, config: &Config) -> syn::Error {
    syn::Error::new_spanned(
        value,
        config.refusal(&format!(
            "`{key}` is published only as a number written out: utoipa cannot read `{}`. \
             Write the number here, so the document says the bound the server enforces",
            value.to_token_stream()
        )),
    )
}

/// A field's doc comment, as rustdoc would join it.
fn doc_text(field: &Field) -> String {
    field
        .attrs
        .iter()
        .filter(|attr| attr.path().is_ident("doc"))
        .filter_map(|attr| match &attr.meta {
            Meta::NameValue(nv) => match &nv.value {
                syn::Expr::Lit(syn::ExprLit {
                    lit: syn::Lit::Str(text),
                    ..
                }) => Some(text.value()),
                _ => None,
            },
            _ => None,
        })
        .map(|line| line.strip_prefix(' ').map(str::to_string).unwrap_or(line))
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string()
}

/// Consumes the `(...)` or `= expr` after a rule that is not mirrored, so the
/// enclosing `parse_nested_meta` reads on to the next rule. It cannot descend
/// with `parse_nested_meta`: a body like `regex(path = *SLUG_RE)` holds an
/// expression, not meta.
fn consume_rule_body(meta: &syn::meta::ParseNestedMeta) {
    if meta.input.peek(syn::token::Paren) {
        let _: Result<proc_macro2::Group, _> = meta.input.parse();
    } else if meta.input.peek(syn::Token![=]) {
        let _: Result<syn::Token![=], _> = meta.input.parse();
        let _: Result<syn::Expr, _> = meta.input.parse();
    }
}

/// The README's Rust blocks, compiled and run as doctests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
