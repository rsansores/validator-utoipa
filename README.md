# validator-utoipa

Attribute macros that bridge [`validator`](https://crates.io/crates/validator)
(runtime DTO validation) and [`utoipa`](https://crates.io/crates/utoipa)
(OpenAPI schema generation). Write your field rules **once** as
`#[validate(...)]`; the macro enforces them at runtime AND mirrors them
into the generated `openapi.json` so they travel through to any frontend
codegen (Zod, Yup, TypeScript types, etc.).

**Status:** not on crates.io yet. If this would solve a real problem for
you, [open an issue](#i-want-this-on-cratesio) and we'll publish.
Until then, depend on it via git (see [Installation](#installation)).

## Why this exists

If you use `validator` + `utoipa` together — common for actix-web /
axum services that auto-generate OpenAPI specs — you end up writing the
same rule twice:

```rust
#[derive(Deserialize, ToSchema, Validate)]
pub struct CreateOrderRequest {
    #[validate(length(min = 1, max = 50))]
    #[schema(min_length = 1, max_length = 50)]      //  ← duplicate
    pub status: String,

    #[validate(range(min = 0.0))]
    #[schema(minimum = 0.0)]                         //  ← duplicate
    pub liters: Option<f64>,
}
```

Drift between the two layers is silent: the runtime rule says `length 1..50`
but the OpenAPI schema says `1..100`, your generated frontend types
silently accept input the backend will reject with a 422. Annoying.

`validator-utoipa` removes the duplicate. You write the `#[validate(...)]`
attribute and the macro emits the matching `#[schema(...)]` for you:

```rust
use validator_utoipa::validated_schema;
use serde::Deserialize;

#[validated_schema]
#[derive(Deserialize)]
pub struct CreateOrderRequest {
    #[validate(length(min = 1, max = 50))]
    pub status: String,

    #[validate(range(min = 0.0))]
    pub liters: Option<f64>,
}
```

The generated `openapi.json` carries `minLength`, `maxLength`, `minimum`,
etc. Single source of truth, zero drift, no extra boilerplate.

## Installation

```toml
[dependencies]
validator-utoipa = { git = "https://github.com/rsansores/validator-utoipa" }
validator        = { version = "0.20", features = ["derive"] }
utoipa           = { version = "5" }
```

You still depend on `validator` and `utoipa` directly — this crate just
emits derives and attributes that reference them. Versions tested:
`validator` 0.20, `utoipa` 5.x.

## Usage

### JSON body DTOs → `#[validated_schema]`

Emits `#[derive(Validate, ToSchema)]` and mirrors rules into
`#[schema(...)]`.

```rust
#[validated_schema]
#[derive(Deserialize)]
pub struct CreateProductRequest {
    #[validate(length(min = 1, max = 100))]
    pub slug: String,

    #[validate(length(min = 1, max = 255))]
    pub name: String,

    #[validate(length(max = 2000))]
    pub description: Option<String>,
}
```

Used in a handler with the actix-web-validator extractor:

```rust
use actix_web_validator::Json;

#[post("/api/products")]
pub async fn create_product(
    Json(req): Json<CreateProductRequest>,  // .validate() fires automatically
) -> Result<HttpResponse, ApiError> { ... }
```

### Query / path parameter DTOs → `#[validated_params]`

Emits `#[derive(Validate, IntoParams)]` and mirrors rules into
`#[param(...)]` (utoipa uses a different attribute name for parameters
than for schemas).

```rust
#[validated_params]
#[derive(Deserialize)]
pub struct OrderListParams {
    #[validate(range(min = 0))]
    pub page: i64,

    #[validate(range(min = 1, max = 200))]
    pub page_size: i64,

    #[validate(length(max = 200))]
    pub search: Option<String>,
}
```

## What the macro mirrors

| `#[validate(...)]` rule | Field type | Emitted attribute |
|---|---|---|
| `length(min = X, max = Y)` | `String` (or `Option<String>`) | `min_length = X, max_length = Y` |
| `length(min = X, max = Y)` | `Vec<T>` (or `Option<Vec<T>>`) | `min_items = X, max_items = Y` |
| `length(equal = N)` | `String` / `Vec<T>` | `min_(length|items) = N, max_(length|items) = N` |
| `range(min = X, max = Y)` | numeric | `minimum = X, maximum = Y` |
| `email` | `String` | `format = Email` |
| `url` | `String` | `format = "uri"` |
| Non-`Option<T>` | (any) | `required` (utoipa handles this automatically) |
| `Option<T>` | (any) | omitted from `required` |

### What does NOT travel

These rules **still enforce server-side** (validator runs them) but the
macro does **not** add a corresponding `#[schema(...)]` entry. Their
constraint won't appear in `openapi.json`, so the frontend won't know
about them automatically.

| Rule | Why not |
|---|---|
| `regex(path = *X)` | The pattern is a runtime `Regex`; the macro can't read the string literal from a static path at compile time. Use the escape hatch below. |
| `custom = "fn_name"` | Arbitrary Rust code, no JSON-Schema counterpart. |
| `must_match(other)` | Cross-field rule; not expressible in JSON-Schema without `if/then/else` (which most codegen ignores). |
| `nested` | The nested type's own rules travel via its own `#[validated_schema]`; the `nested` directive itself is structural. |
| `contains`, `does_not_contain` | Could in theory map to `pattern`, but the regex semantics aren't 1:1. |
| `non_control_character`, `credit_card`, `phone`, `ip*` | Validator-specific formats with no JSON-Schema equivalents that codegen tools understand widely. |

### Escape hatch: hand-written `#[schema(pattern = "...")]`

For `regex` rules where you want the pattern to surface in OpenAPI,
pair the `validate` attribute with a hand-written `#[schema(...)]`:

```rust
const SLUG_PATTERN: &str = r"^[a-z0-9]+(?:-[a-z0-9]+)*$";

static SLUG_RE: std::sync::LazyLock<regex::Regex> =
    std::sync::LazyLock::new(|| regex::Regex::new(SLUG_PATTERN).unwrap());

#[validated_schema]
#[derive(Deserialize)]
pub struct CreateProductRequest {
    #[validate(regex(path = *SLUG_RE), length(min = 1, max = 100))]
    #[schema(pattern = r"^[a-z0-9]+(?:-[a-z0-9]+)*$")]
    pub slug: String,
    // ...
}
```

The macro preserves any pre-existing `#[schema(...)]` and emits its
mirrored entries alongside, so the field ends up with **both** the
hand-written `pattern` and the auto-mirrored `min_length` /
`max_length`.

> Why isn't the pattern auto-extracted from `SLUG_PATTERN`?
> The macro runs at compile time on source tokens; it would have to
> evaluate the const path. utoipa's `pattern = ...` accepts only a
> string literal, so we can't even forward the path. If validator
> ever adds `regex(pattern = "literal")` syntax, the macro will
> auto-bridge it.

## Full expansion example

The dev writes:

```rust
#[validated_schema]
#[derive(Deserialize)]
pub struct CreateProductRequest {
    #[validate(length(min = 1, max = 100))]
    pub slug: String,
    #[validate(length(min = 1, max = 255))]
    pub name: String,
    #[validate(length(max = 2000))]
    pub description: Option<String>,
}
```

The macro expands to:

```rust
#[derive(::validator::Validate, ::utoipa::ToSchema)]
#[derive(Deserialize)]
pub struct CreateProductRequest {
    #[validate(length(min = 1, max = 100))]
    #[schema(min_length = 1, max_length = 100)]
    pub slug: String,

    #[validate(length(min = 1, max = 255))]
    #[schema(min_length = 1, max_length = 255)]
    pub name: String,

    #[validate(length(max = 2000))]
    #[schema(max_length = 2000)]
    pub description: Option<String>,
}
```

Which produces this `openapi.json` fragment:

```json
{
  "CreateProductRequest": {
    "type": "object",
    "required": ["slug", "name"],
    "properties": {
      "slug": { "type": "string", "minLength": 1, "maxLength": 100 },
      "name": { "type": "string", "minLength": 1, "maxLength": 255 },
      "description": {
        "type": ["string", "null"],
        "maxLength": 2000
      }
    }
  }
}
```

Frontend codegen (e.g. via
[`openapi-zod-client`](https://github.com/astahmer/openapi-zod-client))
then produces a Zod schema that mirrors the same rules without any
manual sync:

```ts
export const CreateProductRequest = z.object({
  slug: z.string().min(1).max(100),
  name: z.string().min(1).max(255),
  description: z.string().max(2000).optional(),
});
```

## Design choices and limitations

### Why an attribute macro, not a derive?

Derives in Rust can only **add** new code; they can't modify the input
struct. The macro needs to insert `#[schema(...)]` attributes onto each
field, which only an attribute macro can do. The use-site cost is one
line — `#[validated_schema]` above the struct instead of inside
`#[derive(...)]`.

### Why mirror, instead of writing `ToSchema` from scratch?

utoipa's `#[derive(ToSchema)]` already handles serde renames, generics,
lifetime parameters, nested types, `$ref` resolution, and dozens of
other corner cases. Re-implementing all of that would multiply the
maintenance surface for no real win. Mirroring `#[validate(...)]` rules
into `#[schema(...)]` attributes lets the existing utoipa derive do
the heavy lifting; this crate is just glue.

### `nested` quirk

When you have `#[validate(length(...), nested)]` on a `Vec<Inner>`,
validator's expansion calls `ValidationError::add_param` with the
inner value to populate the error message — and that requires
`Inner: Serialize`. So **any inner type referenced by `nested` must
derive `Serialize`** even if you'd otherwise only deserialize it.
This isn't a quirk of this crate; it's how validator's macro expands.

```rust
#[validated_schema]
#[derive(Serialize, Deserialize)]    // Serialize required by `nested` below
pub struct Tag {
    #[validate(length(min = 1, max = 50))]
    pub label: String,
}

#[validated_schema]
#[derive(Deserialize)]
pub struct CreatePost {
    #[validate(length(min = 1, max = 10), nested)]
    pub tags: Vec<Tag>,
}
```

If you omit `Serialize` on the nested type, you'll see a compile error
pointing at `ValidationError::add_param`'s `Serialize` bound. The fix
is one derive away.

### Things it doesn't do (on purpose)

- **Doesn't try to be smart about `Option<T>` for `required`.** utoipa
  already detects `Option<T>` and omits the field from `required`. We
  don't second-guess that.
- **Doesn't strip the original `#[validate(...)]`.** Both attributes
  are preserved so `validator` and `utoipa` each see what they need.
- **Doesn't validate that the field type matches the rule.** If you
  put `#[validate(email)]` on an `i64`, validator will fail at compile
  time, not us. We're a syntax-level bridge.

### Things it might do later

- `length(equal = N)` on `Vec<T>` (works for `String`; not yet
  forwarded to `min_items` / `max_items`).
- Better diagnostics when a rule isn't recognised (currently silently
  skipped).
- An opt-out: `#[validated_schema(skip_openapi)]` to disable mirroring
  for a specific field while keeping the derives.

PRs welcome for any of these.

## I want this on crates.io

Right now it's git-only because:

1. The author uses this exactly once (in one project) and doesn't want
   to publish a name they can't promise to maintain forever.
2. Git deps work fine for nearly all real consumers.

If you have a real use case and want this on crates.io,
**[file an issue](https://github.com/rsansores/validator-utoipa/issues/new)**
saying so. If even one person other than the author wants it published,
the calculus changes and a 0.1.0 ships. The code is ready — only the
maintenance commitment is the blocker.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT License ([LICENSE-MIT](LICENSE-MIT))

at your option.

## Contributing

Issues and PRs welcome. The codebase is ~250 lines of `syn`/`quote`;
nothing exotic. Run `cargo test` to execute the trybuild snapshots.

Unless you explicitly state otherwise, any contribution intentionally
submitted for inclusion in the work by you, as defined in the
Apache-2.0 license, shall be dual licensed as above, without any
additional terms or conditions.
