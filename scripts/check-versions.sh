#!/usr/bin/env bash
# The two crates are released together, at one version: the root
# Cargo.toml's. Fails when validator-utoipa's `=` pin of
# validator-utoipa-core says otherwise, or, given a version (a release's,
# without its `v`), when that is not the version, or the changelog has no
# dated entry for it.
set -euo pipefail
cd "$(dirname "$0")/.."

version=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"$/\1/p' Cargo.toml)
[ -n "$version" ] || { echo "no version in the root Cargo.toml's [workspace.package]" >&2; exit 1; }

wrong=0
pin=$(sed -n 's/^validator-utoipa-core = { version = "=\([^"]*\)".*/\1/p' validator-utoipa/Cargo.toml)
if [ "$pin" != "$version" ]; then
  echo "validator-utoipa's pin of validator-utoipa-core says ${pin:-nothing}, and the root Cargo.toml $version" >&2
  wrong=1
fi

if [ $# -gt 0 ]; then
  [ "$1" = "$version" ] || { echo "the release is $1, and the root Cargo.toml says $version" >&2; wrong=1; }
  grep -q "^## $version — [0-9]\{4\}-[0-9]\{2\}-[0-9]\{2\}$" CHANGELOG.md \
    || { echo "CHANGELOG.md has no entry \"## $version — <date>\"" >&2; wrong=1; }
fi

[ "$wrong" = 0 ] && echo "every version is $version"
exit "$wrong"
