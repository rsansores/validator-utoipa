//! Every struct under `tests/cases/` expanded with a host's configuration —
//! three wrappers, the shapes of a real application's — and compared with
//! the expansion checked in beside it (`<case>.expanded.rs`).
//! `VALIDATOR_UTOIPA_BLESS=1` writes the expansions anew; read the
//! difference before committing it.

use proc_macro2::TokenStream;
use quote::{quote, ToTokens};
use std::path::{Path, PathBuf};
use validator_utoipa_core::{expand, try_expand, Config, Published, Target, Wrapper};

/// The configuration of an application with a tri-state `Patch<T>`, an
/// `Omittable<T>` and a `PageSize` that carries its default.
fn host() -> Config {
    Config::new()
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
        .wrapper(
            Wrapper::new("Omittable")
                .only(Target::Schema)
                .published_as(Published::Payload)
                .default_rule(quote!(nested))
                .serde_default(),
        )
        .wrapper(
            Wrapper::new("PageSize")
                .only(Target::Params)
                .inline()
                .rule(quote!(range(min = ::app::pagination::PAGE_SIZE_MIN)))
                .serde_default(),
        )
}

fn cases() -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/cases");
    let mut cases: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| !p.to_string_lossy().ends_with(".expanded.rs"))
        .collect();
    cases.sort();
    assert!(!cases.is_empty(), "no case under {}", dir.display());
    cases
}

/// The case's struct without the attribute, and the target the attribute
/// names.
fn read(case: &Path) -> (Target, syn::ItemStruct) {
    let file = syn::parse_file(&std::fs::read_to_string(case).unwrap()).unwrap();
    let Ok([syn::Item::Struct(mut item)]) = <[syn::Item; 1]>::try_from(file.items) else {
        panic!("{} holds one struct", case.display());
    };
    let at = item
        .attrs
        .iter()
        .position(|a| {
            a.path().is_ident("validated_schema") || a.path().is_ident("validated_params")
        })
        .unwrap();
    let target = if item.attrs.remove(at).path().is_ident("validated_schema") {
        Target::Schema
    } else {
        Target::Params
    };
    (target, item)
}

fn pretty(tokens: TokenStream) -> String {
    prettyplease::unparse(&syn::parse2(tokens).unwrap())
}

#[test]
fn every_case_expands_as_checked_in() {
    let bless = std::env::var_os("VALIDATOR_UTOIPA_BLESS").is_some();
    let mut differ = Vec::new();
    for case in cases() {
        let (target, item) = read(&case);
        let expanded = pretty(try_expand(target, &host(), item).unwrap());
        let golden = case.with_extension("expanded.rs");
        if bless {
            std::fs::write(&golden, &expanded).unwrap();
        } else if std::fs::read_to_string(&golden).ok().as_deref() != Some(&expanded) {
            differ.push(format!("{}:\n{expanded}", golden.display()));
        }
    }
    assert!(
        differ.is_empty(),
        "expanded otherwise than checked in (VALIDATOR_UTOIPA_BLESS=1 writes it):\n{}",
        differ.join("\n")
    );
}

#[test]
fn without_wrappers_a_wrapper_field_is_left_as_written() {
    for case in cases() {
        let (target, item) = read(&case);
        let plain = try_expand(target, &Config::new(), item.clone())
            .unwrap()
            .to_string();
        let hosted = try_expand(target, &host(), item).unwrap().to_string();
        assert!(!plain.contains("value_type"), "{plain}");
        assert!(!plain.contains("inline"), "{plain}");
        assert!(!plain.contains("Absent leaves"), "{plain}");
        let wraps = ["Patch <", "Omittable <", "PageSize"]
            .iter()
            .any(|w| hosted.contains(w));
        assert_eq!(
            plain == hosted,
            !wraps || case.ends_with("params_in_path.rs")
        );
    }
}

fn refusal(target: Target, config: &Config, item: TokenStream) -> String {
    try_expand(target, config, syn::parse2(item).unwrap())
        .unwrap_err()
        .to_string()
}

#[test]
fn a_required_option_is_refused() {
    let said = refusal(
        Target::Schema,
        &Config::new(),
        quote!(
            struct A {
                #[validate(length(max = 3), required)]
                a: Option<String>,
            }
        ),
    );
    assert!(
        said.starts_with("a required field is a plain `T`"),
        "{said}"
    );
    assert!(said.ends_with("missing or `null`"), "{said}");
    // An `Option` that is not required, and a required plain field, are not.
    for item in [
        quote!(
            struct A {
                #[validate(length(max = 3))]
                a: Option<String>,
            }
        ),
        quote!(
            struct A {
                #[validate(required)]
                a: String,
            }
        ),
    ] {
        assert!(try_expand(Target::Schema, &Config::new(), syn::parse2(item).unwrap()).is_ok());
    }
}

#[test]
fn a_flattened_part_is_refused_in_either_target() {
    for target in [Target::Schema, Target::Params] {
        let said = refusal(
            target,
            &Config::new(),
            quote!(
                struct A {
                    #[serde(default, flatten)]
                    part: B,
                }
            ),
        );
        assert!(
            said.starts_with("a request type cannot `#[serde(flatten)]`"),
            "{said}"
        );
    }
}

#[test]
fn a_pattern_in_halves_is_refused() {
    for (target, item) in [
        (
            Target::Schema,
            quote!(
                struct A {
                    #[validate(regex(path = *R))]
                    a: String,
                }
            ),
        ),
        (
            Target::Params,
            quote!(
                struct A {
                    #[validate(length(max = 3), regex(path = *R))]
                    a: String,
                }
            ),
        ),
        (
            Target::Schema,
            quote!(
                struct A {
                    #[schema(pattern = "^a$")]
                    a: String,
                }
            ),
        ),
        (
            Target::Params,
            quote!(
                struct A {
                    #[param(pattern = "^a$")]
                    a: String,
                }
            ),
        ),
    ] {
        let said = refusal(target, &Config::new(), item);
        assert!(said.ends_with("published as the same literal"), "{said}");
    }
}

#[test]
fn a_pattern_that_does_not_parse_is_refused_where_it_is_written() {
    let said = refusal(
        Target::Schema,
        &Config::new(),
        quote!(
            struct A {
                #[pattern(r"^(a$")]
                a: String,
            }
        ),
    );
    assert!(said.starts_with("not a valid pattern: "), "{said}");
    let said = refusal(
        Target::Schema,
        &Config::new(),
        quote!(
            struct A {
                #[pattern(3)]
                a: String,
            }
        ),
    );
    assert_eq!(said, "expected string literal");
}

#[test]
fn a_refusal_ends_with_the_host_s_note() {
    let config = Config::new().refusal_note("see the API guide");
    let said = refusal(
        Target::Schema,
        &config,
        quote!(
            struct A {
                #[serde(flatten)]
                part: B,
            }
        ),
    );
    assert!(said.ends_with("of its own (see the API guide)"), "{said}");
    // A pattern that does not parse is no rule of the expansion's: no note.
    let said = refusal(
        Target::Schema,
        &config,
        quote!(
            struct A {
                #[pattern("(")]
                a: String,
            }
        ),
    );
    assert!(!said.contains("API guide"), "{said}");
}

#[test]
fn the_attribute_takes_no_arguments_and_annotates_a_struct() {
    let said = expand(
        Target::Schema,
        &Config::new(),
        quote!(rename_all = "camelCase"),
        quote!(
            struct A {
                a: String,
            }
        ),
    )
    .to_string();
    assert!(said.contains("the attribute takes no arguments"), "{said}");
    let said = expand(
        Target::Params,
        &Config::new(),
        TokenStream::new(),
        quote!(
            enum A {
                B,
            }
        ),
    )
    .to_string();
    assert!(said.contains("compile_error"), "{said}");
}

#[test]
fn a_wrapper_publishing_its_payload_needs_one() {
    // `Patch` with no type argument has no payload to publish: left alone.
    let item: syn::ItemStruct = syn::parse2(quote!(
        struct A {
            a: Patch,
        }
    ))
    .unwrap();
    let out = try_expand(Target::Schema, &host(), item)
        .unwrap()
        .to_string();
    assert!(!out.contains("value_type"), "{out}");
}

#[test]
fn the_first_of_two_wrappers_of_one_name_applies() {
    let config = Config::new()
        .wrapper(Wrapper::new("Id").inline())
        .wrapper(Wrapper::new("Id").serde_default());
    let item: syn::ItemStruct = syn::parse2(quote!(
        struct A {
            a: Id,
        }
    ))
    .unwrap();
    let out = try_expand(Target::Schema, &config, item)
        .unwrap()
        .to_string();
    assert!(out.contains("# [schema (inline)]"), "{out}");
    assert!(!out.contains("serde"), "{out}");
}

#[test]
fn a_tuple_struct_is_derived_and_left_as_it_is() {
    let item: syn::ItemStruct = syn::parse2(quote!(
        struct A(String);
    ))
    .unwrap();
    let out = try_expand(Target::Schema, &host(), item.clone()).unwrap();
    let item = item.into_token_stream();
    assert_eq!(
        out.to_string(),
        quote!(#[derive(::validator::Validate, ::utoipa::ToSchema)] #item).to_string()
    );
}

#[test]
fn a_bound_not_written_as_a_number_is_refused() {
    for item in [
        quote!(
            struct A {
                #[validate(range(min = MIN_STOCK, max = 500))]
                a: i64,
            }
        ),
        quote!(
            struct A {
                #[validate(range(exclusive_max = limits::MAX))]
                a: f64,
            }
        ),
        quote!(
            struct A {
                #[validate(length(max = MAX_NAME))]
                a: String,
            }
        ),
        quote!(
            struct A {
                #[validate(length(min = 1 + 1))]
                a: String,
            }
        ),
    ] {
        let said = refusal(Target::Schema, &Config::new(), item);
        assert!(
            said.contains("is published only as a number written out"),
            "{said}"
        );
    }
    let said = refusal(
        Target::Schema,
        &Config::new().refusal_note("see docs/api.md"),
        quote!(
            struct A {
                #[validate(range(min = MIN_STOCK))]
                a: i64,
            }
        ),
    );
    assert!(
        said.starts_with(
            "`min` is published only as a number written out: utoipa cannot read `MIN_STOCK`"
        ),
        "{said}"
    );
    assert!(said.ends_with("(see docs/api.md)"), "{said}");
    // Numbers, negative ones and a rule's code or message are read.
    let item = quote!(
        struct A {
            #[validate(range(min = -1.5, max = 2, code = "out_of_range", message = "no"))]
            a: f64,
        }
    );
    let out = try_expand(Target::Schema, &Config::new(), syn::parse2(item).unwrap())
        .unwrap()
        .to_string();
    assert!(
        out.contains("# [schema (minimum = - 1.5 , maximum = 2)]"),
        "{out}"
    );
}

#[test]
fn a_pattern_read_otherwise_by_ecma_262_is_refused() {
    for (pattern, construct) in [
        (r"(?i)^abc$", "the inline flags `(?i)`"),
        (r"^(?i:abc)$", "the inline flags `i`"),
        (r"\Aabc\z", "the assertion `\\A`"),
        (r"^(?P<word>abc)$", "the named group `(?P<word>abc)`"),
        (r"^\p{L}+$", "the Unicode class `\\p{L}`"),
        (r"^[\pL]+$", "the Unicode class `\\pL`"),
        (r"^\d+$", "`\\d` (Unicode in Rust"),
        (r"^[\w-]+$", "`\\w` (Unicode in Rust"),
        (r"^[[:alpha:]]+$", "the POSIX class `[:alpha:]`"),
        (r"^[a-z&&[^aeiou]]+$", "the class operation `a-z&&[^aeiou]`"),
        (r"^\x{41}$", "the escape `\\x{41}`"),
        (r"^\u{41}$", "the escape `\\u{41}`"),
        (r"^\U00000041$", "the escape `\\U00000041`"),
        (r"^\a$", "the escape `\\a`"),
        (r"^\#$", "the escape `\\#`"),
        (r"^a}$", "the bare `}`"),
        (r"^[]a]$", "the bare `]`"),
        (r"^abc\b", "the assertion `\\b` (a Unicode word boundary"),
        (
            r"^\<abc$",
            "the assertion `\\<` (ECMA-262 has no such assertion)",
        ),
        (
            r"\Aabc$",
            "the assertion `\\A` (ECMA-262 has no such assertion)",
        ),
        (r"^a{2, 3}$", "the repetition `{2, 3}` with blanks inside"),
        (r"^a{ 2 }$", "the repetition `{ 2 }` with blanks inside"),
        (r"^abc\B", "the assertion `\\B`"),
        (r"^.+$", "`.` (Rust's matches"),
        (r"^\s*$", "`\\s` (Rust's also matches U+0085"),
        (r"^[^@\S]$", "`\\S` (Rust's also matches U+0085"),
        (r"^(?<a.b>x)$", "the named group `(?<a.b>x)`"),
        (r"^a^*$", "the repetition"),
    ] {
        let said = refusal(
            Target::Schema,
            &Config::new(),
            quote!(
                struct A {
                    #[pattern(#pattern)]
                    a: String,
                }
            ),
        );
        assert!(said.starts_with(construct), "{pattern}: {said}");
        assert!(
            said.ends_with("Write it with constructs both read alike"),
            "{said}"
        );
    }
    // What both read alike.
    for pattern in [
        r"^[ \t\n\r]*[^ \t\n\r]",
        r"^[^@ \t\n\r]+@[^@ \t\n\r]+\.[^@ \t\n\r]+$",
        r"^[^\x00]*[^ \x00][^\x00]*$",
        r"^(?:[0-9A-Fa-f] *){8,16}$",
        r"^[A-ZÑ&]{3,4}[0-9]{2}$",
        r"^(?<word>abc)$",
        r"^[a-z0-9_-]+$",
        r"^\+[1-9][0-9]{7,14}?$",
        r"^[^/\\]*$",
        r"^[\]\-\^]|\u00e9|\x41|\t\n\r\f\v|\(\)\{\}\[\]\|\.\*\?\$\/$",
        r"^a(?:)|$",
        // Rust's `\s`, written out.
        r"^[\t-\r \u0085\u00a0\u1680\u2000-\u200a\u2028\u2029\u202f\u205f\u3000]*[^\t-\r \u0085\u00a0\u1680\u2000-\u200a\u2028\u2029\u202f\u205f\u3000]",
    ] {
        let item = quote!(
            struct A {
                #[pattern(#pattern)]
                a: String,
            }
        );
        assert!(
            try_expand(Target::Schema, &Config::new(), syn::parse2(item).unwrap()).is_ok(),
            "{pattern}"
        );
    }
}

#[test]
fn a_wrapper_respects_a_serde_default_among_other_entries() {
    let item = quote!(
        struct A {
            #[serde(rename(deserialize = "b"), default)]
            a: Patch<String>,
        }
    );
    let out = try_expand(Target::Schema, &host(), syn::parse2(item).unwrap())
        .unwrap()
        .to_string();
    assert_eq!(out.matches("default").count(), 1, "{out}");
}

#[test]
fn a_described_paragraph_is_written_as_doc_comment_lines() {
    let config =
        Config::new().wrapper(Wrapper::new("Patch").described("First line.\n\nSecond paragraph."));
    let item = quote!(
        struct A {
            a: Patch<String>,
        }
    );
    let out = try_expand(Target::Schema, &config, syn::parse2(item).unwrap())
        .unwrap()
        .to_string();
    assert!(
        out.contains(r#"# [doc = " First line."] # [doc = ""] # [doc = " Second paragraph."]"#),
        "{out}"
    );
}

#[test]
fn a_bound_written_by_hand_that_the_rule_contradicts_is_refused() {
    let said = refusal(
        Target::Schema,
        &Config::new(),
        quote!(
            struct A {
                #[validate(length(max = 3))]
                #[schema(max_items = 5)]
                a: Vec<String>,
            }
        ),
    );
    assert!(
        said.starts_with("`max_items = 5` written by hand publishes another bound"),
        "{said}"
    );
    let said = refusal(
        Target::Params,
        &Config::new(),
        quote!(
            struct A {
                #[validate(range(min = 1))]
                #[param(style = Form, minimum = 0)]
                a: i64,
            }
        ),
    );
    assert!(said.contains("`minimum = 0`"), "{said}");
    // Integers beyond 2^53, which a float would not tell apart.
    let said = refusal(
        Target::Schema,
        &Config::new(),
        quote!(
            struct A {
                #[validate(range(max = 9007199254740993))]
                #[schema(maximum = 9007199254740992)]
                a: i64,
            }
        ),
    );
    assert!(said.contains("`maximum = 9007199254740992`"), "{said}");
    // The same bound, however written, is published once.
    let item = quote!(
        struct A {
            #[validate(range(min = 1_000, max = 2, exclusive_min = -5))]
            #[schema(minimum = 1000u32, exclusive_minimum = -5.0_f64)]
            a: i64,
        }
    );
    let out = try_expand(Target::Schema, &Config::new(), syn::parse2(item).unwrap())
        .unwrap()
        .to_string();
    assert!(out.contains("# [schema (maximum = 2)]"), "{out}");
}

#[test]
fn a_bound_written_by_hand_is_found_among_types_and_flags() {
    let item = quote!(
        struct A {
            #[validate(length(max = 100))]
            #[param(value_type = Vec<HashMap<String, i32>>, style = Form, explode = false, max_items = 100)]
            a: Option<Vec<Token>>,
        }
    );
    let out = try_expand(Target::Params, &Config::new(), syn::parse2(item).unwrap())
        .unwrap()
        .to_string();
    assert_eq!(out.matches("max_items").count(), 1, "{out}");
}
