# Releasing

`validator-utoipa-core` and `validator-utoipa` are released together, at one
version, by one click: **Actions → Release → Run workflow** on `main`, with
the version. `.github/workflows/release.yml` then:

1. sets the version everywhere it is written — the root `Cargo.toml` and
   `validator-utoipa`'s `=` pin of `validator-utoipa-core` — brings the
   lockfile along and dates the changelog's unreleased entry
   (`scripts/set-version.sh`), in the working tree only, and packs and
   verifies both crates at it;
2. runs CI on the commit released — the tree before the version is set; the
   version's own change is verified by step 1's `cargo package`, which
   builds each crate from its tarball;
3. waits for a maintainer to approve the `release` environment, then
   publishes `validator-utoipa-core`, then `validator-utoipa`;
4. only once crates.io took both, commits `release: v<version>` on the
   commit released, tags it `v<version>`, pushes the tag, and moves `main`
   to it.

*Dry run* does steps 1 and 2 and publishes, commits and tags nothing.
Nothing is published from a workstation, but the first version (below).

The attributes pin the core exactly (`=`): a host that writes its own
attributes with the core gets the expansion `validator-utoipa` has at the
same version. What a struct expands to is part of the contract — a host
compares its expansions, or its OpenAPI document — so a release that changes
any expansion checked in under `validator-utoipa-core/tests/cases/` (an
attribute more or less, another order, a rule now mirrored where it was
not), or that refuses something accepted before, is a minor release
(`0.2.0`). Only a release that changes no existing expansion and refuses
nothing new — a new `Wrapper` option, a new public function, a fix to the
docs — is a patch (`0.1.1`).

Before the click, the changelog's entry for the release is written: an
`## <version> — unreleased` (or `## Unreleased`) heading the release dates.
It says, for a host upgrading, what in the API changed (the difference in
`public-api/`), any change in what a struct expands to (the difference in
`validator-utoipa-core/tests/cases/*.expanded.rs`), and any refusal added —
a new refusal fails the build of every host that wrote what it refuses.

A release that fails half-way for a cause outside the code (a token, an
approval, the network) — the core published, the attributes refused — is
finished by fixing that cause and running the failed jobs again: a
publication whose version crates.io already has says so and succeeds. A
failure that needs a change to the code needs a new version. The release
refuses a version that is not semver, one tagged already, and a run on any
branch but `main`. The tag is pushed on its own; `main` is moved to it
after, and refused when something was merged while the release ran — the
release is out all the same, and the tag is merged into `main` by a pull
request.

Nothing that compiles holds a credential. The `prepare` job packs and
verifies the tarballs, the version set; the publishing job packs the same
tree again and publishes it without building it (`cargo publish
--no-verify`, in `scripts/publish-crate.sh`), so no build script or proc
macro runs next to a token. Every action is pinned to a commit
(`.github/dependabot.yml` proposes the new ones, and the lockfile's), CI's
`workflows` job runs [zizmor](https://docs.zizmor.sh) over the workflows,
and a scheduled workflow (`advisories.yml`) looks every day for an advisory
published against what the lockfile holds.

## The first version, by hand

crates.io attaches a Trusted Publisher only to a crate that exists, so
0.1.0, the first version of each crate, is published from a maintainer's
workstation, with the maintainer's crates.io token (`cargo login`), from the
release commit, as the workflow would:

```sh
git switch main && git pull --ff-only
scripts/set-version.sh 0.1.0 "$(date -u +%F)"
cargo package --locked --workspace --exclude wrappers-example --exclude wrappers-macros
git commit -am "release: v0.1.0"
git tag -a v0.1.0 -m v0.1.0
scripts/publish-crate.sh validator-utoipa-core 0.1.0
scripts/publish-crate.sh validator-utoipa 0.1.0
git push origin v0.1.0 main
```

## Once, after the first version

- In the repository's settings, **Environments → New environment**
  `release`, with the maintainers who approve a release as its required
  reviewers.
- Make the workflow the only publisher: on crates.io, each crate's
  **Settings → Trusted Publishing → Add**: owner `rsansores`, repository
  `validator-utoipa`, workflow `release.yml`, environment `release`.

The workflow gets a token for each publication from crates.io itself, valid
for minutes, and no secret is stored: the `release` environment holds none.
It still names `CARGO_REGISTRY_TOKEN` as a fallback, for a crate whose trust
is lost; set it as an environment secret only for as long as it takes to
publish, and revoke it after.

docs.rs builds each crate with its defaults; neither has a feature.
