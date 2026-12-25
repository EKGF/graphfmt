#!/usr/bin/env bash

# Fetch the OBO ontologies that the integration test formats, each at a fixed
# release, and check that they are the files that the test was written against.
# Usage: fetch-obo.sh <new directory>

# Name, SHA-256 checksum, and path on raw.githubusercontent.com. The Sequence
# Ontology has no tag for its last release, so that one is a commit.
files=(
    'bfo ca399c2b8b79f4d12b296d5c4ea4c00940e1f82cee7d1a50ddc292aa4f6c4666 BFO-ontology/BFO/v2019-08-26/bfo_classes_only.owl'
    'iao c27ff2964a2ad8165bc365698b628aae95108411384aa4450e6e1b1e82bf0f41 information-artifact-ontology/IAO/v2026-03-30/iao.owl'
    'obi 467e12b47f5fffcae3231e9b9b6747b5903deb314887175482e3999a174babd9 obi-ontology/obi/v2026-11-03/obi.owl'
    'ro 9a3190d49564743aa00f0b0f2e2d9c5fc5673ac7bb3c369284bf490294d42f77 oborel/obo-relations/v2026-09-04/ro.owl'
    'so 28d19f7767d8848ceb9088658079ede9b467f4ee95205220520229a45582c6aa The-Sequence-Ontology/SO-Ontologies/4340c143bac3578bba0c013d02e8c5f0e51ad14a/Ontology_Files/so.owl'
)

if (($# < 1)); then
    printf 'usage: %s <new directory>\n' "$0" >&2
    exit 2
fi
if [[ -e $1 ]]; then
    printf '%s exists already\n' "$1" >&2
    exit 1
fi
if command -v sha256sum > /dev/null; then
    checksum=(sha256sum)
else
    checksum=(shasum -a 256)
fi
mkdir -p "$1" || exit $?
for file in "${files[@]}"; do
    read -r name expected path <<< "$file"
    target=$1/$name.owl
    curl --silent --show-error --fail --location --retry 3 \
        --output "$target" "https://raw.githubusercontent.com/$path" || exit $?
    found=$("${checksum[@]}" < "$target") || exit $?
    if [[ ${found%% *} != "$expected" ]]; then
        printf '%s: the checksum is %s, not %s\n' "$name" "${found%% *}" "$expected" >&2
        exit 1
    fi
done
