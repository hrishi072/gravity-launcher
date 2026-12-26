#!/bin/sh
# Builds the RPMs into dist/ from the current commit. Run it inside the image
# from packaging/Containerfile. Dependencies are packed into the source RPM, so
# the compile step itself needs no network and anyone can rebuild it offline.
set -eu
cd "$(dirname "$0")/.."
git config --global --add safe.directory "$PWD"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
spec_version=$(sed -n 's/^Version: *//p' packaging/gravity-launcher.spec)
if [ "$version" != "$spec_version" ]; then
    echo "Cargo.toml says $version but the spec says $spec_version" >&2
    exit 1
fi

top=$(mktemp -d)
mkdir -p "$top/SOURCES" "$top/vendor/.cargo"
git archive --prefix="gravity-launcher-$version/" -o "$top/SOURCES/gravity-launcher-$version.tar.gz" HEAD
cargo vendor --locked --quiet "$top/vendor/vendor" >/dev/null
cat > "$top/vendor/.cargo/config.toml" <<'EOF'
[source.crates-io]
replace-with = "vendored-sources"
[source.vendored-sources]
directory = "vendor"
EOF
tar -C "$top/vendor" -czf "$top/SOURCES/vendor.tar.gz" .cargo vendor

rpmbuild -ba --define "_topdir $top" packaging/gravity-launcher.spec
mkdir -p dist
find "$top/RPMS" "$top/SRPMS" -name '*.rpm' ! -name '*debug*' -exec cp {} dist/ \;
ls -l dist
