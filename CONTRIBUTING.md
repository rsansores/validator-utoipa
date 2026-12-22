# Contributing

Issues and pull requests are welcome.

## The crates

- `validator-utoipa-core/` — the expansion: what each rule publishes, what is
  refused, what a wrapper adds. Every change of behaviour is made here.
- `validator-utoipa/` — the two attributes, `expand` with `Config::new()`.
- `tools/parity/` — the parity tool ([below](#the-parity-tool)). Not
  published.
- `examples/wrappers/` — an application with wrapper types of its own: its
  proc-macro crate (`macros/`), its types, and what its request types publish
  and enforce (`tests/requests.rs`). Not published.

## The tests

```sh
cargo test --workspace --all-features
```

The suite needs no service.

- `validator-utoipa-core/tests/expansion.rs` expands every struct under
  `tests/cases/` with an application's configuration and compares it with
  the expansion checked in beside it (`<case>.expanded.rs`, formatted).
  `VALIDATOR_UTOIPA_BLESS=1` writes them anew; read the difference before
  committing it. A new rule, or a new shape of field, comes with a case. The
  same file holds the refusals, and what `Config::new()` leaves alone.
- `validator-utoipa/tests/basic.rs` builds request types through the
  attributes and checks both halves: what `validate()` refuses and what the
  OpenAPI document publishes.
- `examples/wrappers/tests/requests.rs` does the same for an application's
  wrappers.

The README's Rust blocks are doctests (`ReadmeDoctests` in
`validator-utoipa/src/lib.rs`), so an example that no longer compiles fails
the suite. The one block a doctest cannot build, the application's
proc-macro crate, is `examples/wrappers/macros/src/lib.rs` line for line,
which `examples/wrappers/tests/readme.rs` holds it to.

## The parity tool

`tools/parity` is for a host moving from a fork of the attributes — a
module written as this crate's expansion was before
`validator-utoipa-core`, with `enum Mode { Body, Params }` and
`fn expand(ItemStruct, Mode) -> syn::Result<proc_macro::TokenStream>` — to
the crate. It expands every struct of the host's trees annotated
`#[validated_schema]` or `#[validated_params]` with the fork and with the
core under the host's configuration, and prints each that expands
otherwise, with both expansions:

```sh
PARITY_REFERENCE=/path/to/host/validated_schema.rs \
PARITY_CONFIG=/path/to/host_config.rs \
cargo run --release --manifest-path tools/parity/Cargo.toml -- /path/to/host
```

`PARITY_CONFIG` is a file with `fn config() -> validator_utoipa_core::Config`.
None printed means the host's OpenAPI document and its validation do not
change. A struct another attribute macro of the host's generates is not
seen, only what is written. The tool is outside the workspace, with a
lockfile of its own; CI runs it with `tools/parity/fixtures/` (the core as
its own reference) over this repository's request types.

## The public API

What a host can name is listed in `public-api/`, one file per crate, and CI
fails when a crate's API is not its list. A change to the API is a change to
the list, made on purpose:

```sh
rustup toolchain install nightly-2026-10-10 --profile minimal
cargo install cargo-public-api --version 0.52.0 --locked
for crate in validator-utoipa validator-utoipa-core; do
  cargo +nightly-2026-10-10 public-api -p "$crate" -s > "public-api/$crate.txt"
done
```

## The README

`scripts/check-links.sh` checks every link the documents and the rustdoc
comments make into the repository, anchors included, against the tree, with
no network; it needs [lychee](https://lychee.cli.rs).

## What CI checks

`.github/workflows/ci.yml`, on every pull request and every push to main:

- **lint** — `cargo fmt --check`; `cargo clippy -D warnings` on every
  target; the docs with `-D warnings`.
- **dependencies** — `cargo deny check` (advisories, licenses, sources and
  unmaintained crates anywhere in the graph; `deny.toml`); **unused** —
  `cargo machete`. A scheduled workflow (`advisories.yml`) runs the
  advisories check daily, on days nothing is pushed, and Dependabot proposes
  the new versions of the actions and the crates.
- **workflows** — zizmor over `.github/`: every action pinned to a commit,
  no token left behind by a checkout, no expression injected into a script.
- **test** — the suite.
- **public-api** — each crate's API against `public-api/`.
- **msrv** — the crates build on Rust 1.85.
- **links** — every link into the repository resolves.
- **parity** — the parity tool formatted, linted, and finding no difference
  with the core as its own reference.
- **package** — `cargo package`, each tarball built as crates.io will, and
  one version everywhere.
