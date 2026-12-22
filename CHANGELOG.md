# Changelog

## 0.1.0 — 2026-12-22

The first publication on crates.io, of two crates at one version:
`validator-utoipa`, the attributes, and `validator-utoipa-core`, the
expansion behind them, for an application that writes its own.

- **`#[validated_schema]`** (a JSON body: `Validate` and `ToSchema`) and
  **`#[validated_params]`** (query parameters: `Validate` and `IntoParams`)
  mirror `length`, `range` (`min`, `max`, `exclusive_min`, `exclusive_max`),
  `email` and `url` into the field's `#[schema(...)]` or `#[param(...)]`.
  `length` bounds the items of a sequence (`Vec`, `VecDeque`, `LinkedList`,
  `HashSet`, `BTreeSet`, `IndexSet`, an array, a slice), read through
  `Option`, `Box`, `Rc`, `Arc`, `Cow` and a wrapper published as its
  payload; on a map it is enforced and not published. A rule's `code` and `message` are read and left to
  validation.
- **`#[pattern(r"…")]`**: a pattern written once, checked to parse where it
  is written, compiled once inside its own `validate` rule (nothing is named
  beside the struct), and published as the same literal. The crate using it
  depends on `regex`.
- **Refused at compile time**, each where the document and the server would
  disagree: `Option<T>` with `#[validate(required)]`; `#[serde(flatten)]`;
  `#[validate(regex(…))]` and a hand-written `pattern`; a `#[pattern]` with any
  construct outside the list Rust's regex and ECMA-262 (with the `u` flag)
  provably read alike — literals, the escapes both define, `[…]` classes of
  literals and ranges, `^`, `$`, groups, alternation and repetition — so
  `.`, `\s`, `\S`, `\d`, `\w`, `\b`, `\B`, `\p{…}`, inline flags and the
  escapes only Rust knows are refused; a `length` or `range` bound that is
  not a number written out (utoipa publishes no constant); a bound written
  by hand that the rule contradicts (one that agrees is kept, and not published twice).
  Arguments to either attribute are refused too.
- **`#[validated_params]` reads the struct from the query string**
  (`#[into_params(parameter_in = Query)]`), unless it writes an
  `#[into_params(...)]` of its own.
- **`validator-utoipa-core`**: `expand` and `try_expand`, with a `Config` of
  the application's wrapper types (`Wrapper`: `only`, `described`,
  `published_as`, `inline`, `rule`, `default_rule`, `serde_default`) and a
  `refusal_note`. A `described` paragraph is written as doc-comment lines,
  so utoipa publishes it with no stray indentation. `Target` and
  `Published` are `#[non_exhaustive]`. `examples/wrappers` is an application with a tri-state
  `Patch<T>`, an `Omittable<T>` and a `PageSize` that carries its default.

Upgrading from the git repository's first commit (never published): a
`#[validate(regex(path = …))]` with a hand-written `#[schema(pattern = …)]`
becomes one `#[pattern(r"…")]`; a required `Option<T>` becomes a plain `T`;
a flattened part is written out or nested under a field of its own; a
bound written as a constant is written as the number; a
`#[validated_params]` struct read from the path says so with
`#[into_params(parameter_in = Path)]`.
