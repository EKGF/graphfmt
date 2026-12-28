#!/usr/bin/env bash

# Fetch the OBO ontologies that the integration test formats, each at a fixed
# release, and check that they are the files that the test was written against.
# A file that is in the directory already, as in one from the cache of CI, is
# checked too, and fetched only if it is not the right one.
# Usage: fetch-obo.sh <directory>

# Name, SHA-256 checksum, repository on GitHub, commit, path, and release. The
# Sequence Ontology has no tag for its last release. The last three are in OWL
# functional syntax, as their authors edit them.
files=(
    'bfo ca399c2b8b79f4d12b296d5c4ea4c00940e1f82cee7d1a50ddc292aa4f6c4666 BFO-ontology/BFO 6ba1893fbda8e9de9e88743d7fc41aff8822b2da bfo_classes_only.owl v2019-08-26'
    'iao c27ff2964a2ad8165bc365698b628aae95108411384aa4450e6e1b1e82bf0f41 information-artifact-ontology/IAO 3006aedacbf813ffd1d2ac15cda10766ca9ed388 iao.owl v2026-03-30'
    'obi 467e12b47f5fffcae3231e9b9b6747b5903deb314887175482e3999a174babd9 obi-ontology/obi 954ec6ab81015db25e1bd756d18ec3fa6a8fd534 obi.owl v2026-11-03'
    'ro 9a3190d49564743aa00f0b0f2e2d9c5fc5673ac7bb3c369284bf490294d42f77 oborel/obo-relations 091f4761ec84657cc336d623e02006d6c351722c ro.owl v2026-09-04'
    'so 28d19f7767d8848ceb9088658079ede9b467f4ee95205220520229a45582c6aa The-Sequence-Ontology/SO-Ontologies 4340c143bac3578bba0c013d02e8c5f0e51ad14a Ontology_Files/so.owl -'
    'bfo-core 7e2fcb7b783b3b637875170b0db080b5a0145b06856d430637944bdb0a7f2172 BFO-ontology/BFO-2020 d8144f41c3c1c9ddee0b332c525dd58889e72d33 21838-2/owl/bfo-core.ofn -'
    'cl-edit f649021280d920c7998d670f1c43d5cae98520c6c69cddcf7643c8ab4eb5b1e3 obophenotype/cell-ontology afd122b65dc89cc2024885af6c93b146d3ea1ae6 src/ontology/cl-edit.owl -'
    'envo-edit 24de2bc2b74bea75f80fdffba76f08def48958ce53f19852313430c892610329 EnvironmentOntology/envo 6a6707391416c73ea6f2edd98f54ad05594d2e6f src/envo/envo-edit.owl -'
)
# Seconds to wait before each new try.
pauses=(5 15 30 60)

# Print the SHA-256 checksum of a file.
checksum_of() {
    local line
    if command -v sha256sum > /dev/null; then
        line=$(sha256sum < "$1") || return 1
    else
        line=$(shasum -a 256 < "$1") || return 1
    fi
    printf '%s\n' "${line%% *}"
}

# Fetch one file of one commit, without the other files of the repository:
# fetch_file <new directory for git> <repository> <commit> <path> <target>
fetch_file() {
    git init -q "$1" || return 1
    git -C "$1" remote add origin "https://github.com/$2.git" || return 1
    git -C "$1" fetch -q --depth 1 --filter=blob:none origin "$3" || return 1
    # The bytes as they are in the commit. This fetches the file.
    git -C "$1" cat-file blob "$3:$4" > "$5" || return 1
}

if (($# != 1)); then
    printf 'usage: %s <directory>\n' "$0" >&2
    exit 2
fi
mkdir -p "$1" || exit 1
work=$(mktemp -d) || exit 1
trap 'rm -rf "$work"' EXIT
export GIT_TERMINAL_PROMPT=0

for file in "${files[@]}"; do
    read -r name expected repository commit path _ <<< "$file"
    target=$1/$name.owl
    if [[ -e $target ]]; then
        found=$(checksum_of "$target") || exit 1
        if [[ $found == "$expected" ]]; then
            printf '%s: already there, the checksum is right\n' "$name"
            continue
        fi
        printf '%s: already there, but the checksum is %s, not %s\n' "$name" "$found" "$expected" >&2
    fi
    try=0
    until fetch_file "$work/$name-$try" "$repository" "$commit" "$path" "$work/$name.owl"; do
        if ((try == ${#pauses[@]})); then
            printf '%s: cannot fetch %s of %s\n' "$name" "$path" "$repository" >&2
            exit 1
        fi
        printf '%s: cannot fetch it, next try in %s s\n' "$name" "${pauses[try]}" >&2
        sleep "${pauses[try]}" || exit 1
        try=$((try + 1))
    done
    found=$(checksum_of "$work/$name.owl") || exit 1
    if [[ $found != "$expected" ]]; then
        printf '%s: the checksum is %s, not %s\n' "$name" "$found" "$expected" >&2
        exit 1
    fi
    mv "$work/$name.owl" "$target" || exit 1
    printf '%s: fetched, the checksum is right\n' "$name"
done
