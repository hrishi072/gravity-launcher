#!/bin/sh
# Fails unless every file that states a version says VERSION.
set -eu
version=$1
cd "$(dirname "$0")/.."
check() { grep -qF -- "$2" "$1" || { echo "$1 does not contain: $2" >&2; exit 1; }; }
check Cargo.toml "version = \"$version\""
check packaging/gravity-launcher.spec "Version:        $version"
check packaging/io.github.hrishi072.GravityLauncher.metainfo.xml "<release version=\"$version\""
check CHANGELOG.md "## $version - "
