# validator-utoipa

Attribute macros that bridge [`validator`](https://crates.io/crates/validator)
(runtime validation) and [`utoipa`](https://crates.io/crates/utoipa) (OpenAPI
schema generation). A field's rules are written **once**, as
`#[validate(...)]`: the server enforces them, and `openapi.json` publishes
them, so a client generated from the document (Zod, Yup, TypeScript) refuses
what the server refuses.

- **Every rule that has a JSON Schema counterpart is published**: `length`,
  `range`, `email`, `url`.
- **A pattern is one literal**: `#[pattern(r"^…$")]` is compiled for
  validation and published as the same string.
- **What the document and the server would disagree on is refused at compile
  time**: a required `Option`, a flattened part, a pattern written in halves.
- **Wrapper types of your own** (a tri-state `Patch<T>`, an `Omittable<T>`, a
  page size carrying its default) get the attributes they want on every field
  that holds them, through
  [`validator-utoipa-core`](#wrapper-types-of-your-own).

```toml
[dependencies]
validator-utoipa = "0.1"
validator = { version = "0.20", features = ["derive"] }
utoipa = "5"
serde = { version = "1", features = ["derive"] }
# Only for `#[pattern]`.
regex = "1"
```

The macros write derives and attributes that name `::validator`, `::utoipa`
and, for a pattern, `::regex`: the crate that uses them depends on each.
Tested with `validator` 0.20 and `utoipa` 5. Rust 1.85 or later.

## Why

With `validator` and `utoipa` side by side, every rule is written twice:

```rust
use serde::Deserialize;
use utoipa::ToSchema;
use validator::Validate;

#[derive(Deserialize, ToSchema, Validate)]
pub struct CreateOrderRequest {
    #[validate(length(min = 1, max = 50))]
    #[schema(min_length = 1, max_length = 50)] // the same rule, again
    pub status: String,

    #[validate(range(min = 0.0))]
    #[schema(minimum = 0.0)] // and again
    pub liters: Option<f64>,
}
```

and the two drift apart without a word: the server refuses a status of 60
characters that the document says is fine, and the generated client sends
it. With the attribute, the rule is written once:

```rust
use serde::Deserialize;
use validator_utoipa::validated_schema;

#[validated_schema]
#[derive(Deserialize)]
pub struct CreateOrderRequest {
    #[validate(length(min = 1, max = 50))]
    pub status: String,

    #[validate(range(min = 0.0))]
    pub liters: Option<f64>,
}
```

## Usage

### A JSON body: `#[validated_schema]`

Derives `validator::Validate` and `utoipa::ToSchema`, and mirrors every rule
into the field's `#[schema(...)]`.

```rust
use serde::Deserialize;
use validator_utoipa::validated_schema;

/// A product, as a form creates it.
#[validated_schema]
#[derive(Deserialize)]
pub struct CreateProductRequest {
    /// Its address in the shop, in lowercase words joined by dashes.
    #[pattern(r"^[a-z0-9]+(-[a-z0-9]+)*$")]
    #[validate(length(min = 1, max = 100))]
    pub slug: String,

    /// What it is called.
    #[validate(length(min = 1, max = 255))]
    pub name: String,

    /// What it is, for a person.
    #[validate(length(max = 2000))]
    pub description: Option<String>,
}
```

### Query parameters: `#[validated_params]`

Derives `validator::Validate` and `utoipa::IntoParams`, and mirrors every
rule into the field's `#[param(...)]` (utoipa's name for it on a parameter).
The parameters are read from the query string
(`#[into_params(parameter_in = Query)]`, which utoipa would otherwise guess
from the extractor wrapping the struct in the handler, by its name), unless
the struct writes an `#[into_params(...)]` of its own.

```rust
use serde::Deserialize;
use validator_utoipa::validated_params;

/// A page of orders.
#[validated_params]
#[derive(Deserialize)]
pub struct OrderListParams {
    /// Which page, from zero.
    #[validate(range(min = 0))]
    pub page: i64,

    /// How many orders a page holds.
    #[validate(range(min = 1, max = 200))]
    pub page_size: i64,

    /// Words the order's customer holds.
    #[validate(length(max = 200))]
    pub search: Option<String>,
}

/// The order a request is for.
#[validated_params]
#[into_params(parameter_in = Path)]
#[derive(Deserialize)]
pub struct OrderPath {
    /// The order's number.
    #[validate(range(min = 1))]
    pub id: i64,
}
```

Neither attribute takes arguments.

## What is published

| Written | Field | Published |
|---|---|---|
| `length(min = X, max = Y)` | text (`String`, `Option<String>`, …) | `min_length = X, max_length = Y` |
| `length(min = X, max = Y)` | a sequence: `Vec`, `VecDeque`, `LinkedList`, `HashSet`, `BTreeSet`, `IndexSet`, an array or a slice, also in an `Option`, `Box`, `Rc`, `Arc` or `Cow` | `min_items = X, max_items = Y` |
| `length(equal = N)` | either | the minimum and the maximum, both `N` |
| `range(min = X, max = Y)` | a number | `minimum = X, maximum = Y` |
| `range(exclusive_min = X, exclusive_max = Y)` | a number | `exclusive_minimum = X, exclusive_maximum = Y` |
| `email` | text | `format = Email` |
| `url` | text | `format = "uri"` |
| `#[pattern(r"…")]` | text | `pattern = r"…"`, and `#[validate(regex(…))]` over a regex compiled once from the same literal |
| a plain `T` | any | required |
| `Option<T>` | any | not required |

A bound is published only as a number written out (`3`, `-1.5`): utoipa
reads no constant, and from anything else takes the next number it finds.
A bound written as a constant's path, or any other expression, is
[refused](#what-is-refused): write the number. A rule's `code` and `message`
are validation's only, and are not published.

What `length` counts is read off the type the field is published as: through
`Option`, and through a [wrapper](#wrapper-types-of-your-own) published as
its payload, so a `Patch<Vec<T>>` bounds the list, not each item's text.

### A pattern

`validator`'s `regex` rule reads a compiled `Regex` from a path, which a
macro cannot read the pattern out of; and utoipa's `pattern` takes only a
literal. Written as two attributes, they drift. `#[pattern(r"…")]` is the
one literal both come from: the macro checks that it parses (a pattern that
does not is refused where it is written), points `#[validate(regex(path =
…))]` at a regex compiled once from it (a `std::sync::LazyLock<regex::Regex>`
inside the rule itself, which names nothing beside the struct), and
publishes the literal.

The server reads the pattern as Rust's `regex` does; the document's readers
— JSON Schema, and the Zod or Yup a client is generated with — as ECMA-262
does, with the `u` flag (Unicode semantics, as JSON Schema asks). The macro
accepts only constructs the two read alike, and refuses anything else, so a
construct not listed here is refused rather than published:

- literal characters, other than a bare `]`, `{` or `}` (escape them);
- the escapes both define the same: `\t`, `\n`, `\v`, `\f`, `\r`, `\xHH`,
  `\uHHHH`, and `\` before one of `^ $ \ . * + ? ( ) [ ] { } | /` (and `-`
  in a class);
- `[…]` and `[^…]` classes of those characters and of ranges between them;
- `^` and `$`;
- groups: `(…)`, `(?:…)` and `(?<name>…)`, the name an ASCII identifier;
- alternation, and the repetitions `?`, `*`, `+`, `{n}`, `{n,}`, `{n,m}`,
  lazy or not (no blank inside the braces: Rust reads `{2, 3}`, ECMA-262
  does not).

Among what is refused, the constructs read differently: `.` (Rust's matches
`\r`, U+2028 and U+2029, ECMA-262's does not: write `[^\n]`), `\s` and `\S`
(Rust's also match U+0085, ECMA-262's U+FEFF: write the whitespace you mean,
as `[ \t\n\r]`, or Rust's own set, which both read alike:
`[\t-\r \u0085\u00a0\u1680\u2000-\u200a\u2028\u2029\u202f\u205f\u3000]`), `\d` and `\w` (Unicode in Rust, ASCII in ECMA-262: write
`[0-9]`), `\b` and `\B` (a Unicode word boundary in Rust, an ASCII one in
ECMA-262), `\a`, `\u{…}`, `\x{…}` and `\U…` (escapes ECMA-262 reads
otherwise or not at all), and a class starting with `]`. Among those
ECMA-262 does not read: inline flags (`(?i)`), `\A` and `\z`,
`(?P<name>…)`, Unicode classes (`\p{L}`), POSIX classes (`[[:alpha:]]`),
nested classes and class operations (`[a-z&&[^aeiou]]`).

```rust
use serde::Deserialize;
use validator::Validate;
use validator_utoipa::validated_schema;

/// A phone number.
#[validated_schema]
#[derive(Deserialize)]
pub struct PhoneRequest {
    /// The number, in E.164.
    #[pattern(r"^\+[1-9][0-9]{7,14}$")]
    pub number: String,
}

let phone = PhoneRequest { number: "5512345678".into() };
assert!(phone.validate().is_err());
```

### What is not published

These rules are still enforced; the document does not say them.

| Rule | Why |
|---|---|
| `custom(function = …)` | Code of the application's, with no JSON Schema counterpart. |
| `must_match(other = …)` | A rule between two fields, which JSON Schema says only with `if`/`then`, and generators ignore. |
| `nested` | The nested type publishes its own rules, under its own `#[validated_schema]`. |
| `contains`, `does_not_contain` | Not a pattern: the text is not a regex. |
| `non_control_character`, `credit_card`, `ip`, … | No format that generators read. |
| `length` on a map (`HashMap`, `BTreeMap`, `IndexMap`) | utoipa has no way to bound an object's entries on a field. |

## What is refused

Each of these makes the document say one thing and the server another, and
fails the build where it is written:

- **`Option<T>` with `#[validate(required)]`.** The document publishes the
  field optional, the server refuses it absent. A required field is a plain
  `T`, which serde refuses when it is missing or `null`.
- **`#[serde(flatten)]`.** A flattened part's fields sit beside the body's
  own, but serde reads them out of a buffer that has forgotten where they
  were: a field inside it that is missing or of the wrong type is refused
  with no path, and no form can tell which field it was. Write the fields
  out, or nest the part under a field of its own.
- **`#[validate(regex(…))]`, and a `pattern` written by hand in
  `#[schema(…)]` or `#[param(…)]`.** Each is half of a pattern; write it
  once, as `#[pattern(r"…")]`.
- **A `#[pattern]` that Rust and ECMA-262 read differently** ([above](#a-pattern)).
- **A `length` or `range` bound that is not a number written out**, such as
  a constant: utoipa would publish another bound, or none.
- **A bound written by hand in `#[schema(...)]` or `#[param(...)]` that the
  rule contradicts** (`max_items = 5` beside `length(max = 3)`).

## Wrapper types of your own

An application's request types often hold types of its own that want the
same attributes on every field: a `Patch<T>` that tells absent, `null` and a
value apart wants `#[serde(default)]` and to be published as an `Option<T>`;
an `Omittable<T>` wants its value validated as `nested`; a page size that
carries the listing's default wants its own schema inlined and a floor.
Written by hand on every field, they are forgotten on some.

A proc-macro crate cannot be configured, so the application writes the two
attributes in a proc-macro crate of its own, with
[`validator-utoipa-core`](https://docs.rs/validator-utoipa-core) — the
expansion behind `validator-utoipa`'s — and describes each wrapper once:

```toml
[lib]
proc-macro = true

[dependencies]
quote = "1.0"
validator-utoipa-core = "0.1"
```

```rust,ignore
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
```

That is [`examples/wrappers/macros`](examples/wrappers/macros/src/lib.rs);
the wrapper types are in [`examples/wrappers`](examples/wrappers/src/lib.rs),
and [`tests/requests.rs`](examples/wrappers/tests/requests.rs) shows what
each field publishes and enforces.

A field holds a wrapper when the last segment of its type's path is the
wrapper's name (`Patch<T>`, `crate::edit::Patch<T>`). Each wrapper adds, in
this order, after the field's own rules are mirrored (so none of these is
published as a rule):

1. `described(…)`: a last paragraph of the field's doc comment, which utoipa
   publishes as its description — for what a schema cannot say, such as
   absent and `null` meaning different things;
2. `published_as(Payload | OptionalPayload)`: `value_type = T` or
   `value_type = Option<T>`, for a `Wrapper<T>` (such a wrapper applies only
   to a field that names its `T`);
3. `inline()`: the wrapper's own schema, inlined;
4. `rule(…)`: a `#[validate(…)]` on every such field; or `default_rule(…)`:
   only on a field that writes no `#[validate(…)]` (nor `#[pattern]`) of its
   own;
5. `serde_default()`: `#[serde(default)]`, unless the field writes a
   `default` of its own — an absent key is the wrapper's `Default`, and the
   field is published as not required.

`only(Target::Schema)` or `only(Target::Params)` keeps a wrapper to bodies or
to parameters; a field of the other kind holding it is left as written.
`refusal_note(…)` ends each refusal above with a pointer to where the
application explains the rule. With `Config::new()` alone, `expand` is
`validator-utoipa`'s own attributes.

## The expansion

```rust
use serde::Deserialize;
use validator_utoipa::validated_schema;

#[validated_schema]
#[derive(Deserialize)]
pub struct CreateUserRequest {
    #[validate(length(min = 1, max = 100))]
    pub name: String,

    #[validate(email, length(max = 254))]
    pub email: Option<String>,

    #[pattern(r"^[a-z]{2}$")]
    pub language: String,
}
```

expands to:

```rust
use serde::Deserialize;

#[derive(::validator::Validate, ::utoipa::ToSchema)]
#[derive(Deserialize)]
pub struct CreateUserRequest {
    #[validate(length(min = 1, max = 100))]
    #[schema(min_length = 1, max_length = 100)]
    pub name: String,

    #[validate(email, length(max = 254))]
    #[schema(max_length = 254, format = Email)]
    pub email: Option<String>,

    #[validate(regex(path = *{
        static PATTERN: ::std::sync::LazyLock<::regex::Regex> =
            ::std::sync::LazyLock::new(|| ::regex::Regex::new(r"^[a-z]{2}$").expect(r"^[a-z]{2}$"));
        &PATTERN
    }))]
    #[schema(pattern = r"^[a-z]{2}$")]
    pub language: String,
}
```

which utoipa publishes as:

```json
{
  "type": "object",
  "required": ["name", "language"],
  "properties": {
    "name": { "type": "string", "minLength": 1, "maxLength": 100 },
    "email": { "type": ["string", "null"], "format": "email", "maxLength": 254 },
    "language": { "type": "string", "pattern": "^[a-z]{2}$" }
  }
}
```

## Good to know

- **The macro is an attribute, not a derive**, because it adds attributes to
  the fields, which a derive cannot do. It writes `#[derive(Validate,
  ToSchema)]` (or `IntoParams`) itself: do not derive them again.
- **It mirrors, and lets utoipa do the rest.** utoipa's derive already reads
  serde's renames, generics, `Option`, nested types and references; the macro
  only adds the rules to what it reads.
- **A hand-written `#[schema(...)]` is kept**, beside the mirrored one:
  utoipa merges them. A key both write (`max_items`, say) is published once,
  the hand-written one, and must say what the rule says.
- **`nested` on a `Vec` with a `length` rule needs the element to be
  `Serialize`**: validator quotes the value in its error
  (`ValidationError::add_param`).
- **A rule on the wrong type** (`email` on an `i64`) is validator's compile
  error, not the macro's.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md); releases, [RELEASING.md](RELEASING.md);
what changed, [CHANGELOG.md](CHANGELOG.md).

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT License ([LICENSE-MIT](LICENSE-MIT))

at your option.

Unless you explicitly state otherwise, any contribution intentionally
submitted for inclusion in the work by you, as defined in the Apache-2.0
license, shall be dual licensed as above, without any additional terms or
conditions.
