//! The README shows the application's proc-macro crate, which a doctest
//! cannot build: it is this example's, line for line.

#[test]
fn the_readme_shows_the_example_s_macros_as_they_are() {
    let readme = include_str!("../../../README.md");
    let macros = include_str!("../macros/src/lib.rs");
    assert!(
        readme.contains(&format!("```rust,ignore\n{macros}```")),
        "README.md's block of the application's attributes is not examples/wrappers/macros/src/lib.rs"
    );
}
