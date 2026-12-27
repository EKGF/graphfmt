#!/usr/bin/env bash

# Fetch the W3C tests for JSON-LD at the commit that the test was written
# against.
# Usage: fetch-jsonld.sh <new directory> [commit]

commit=${2:-fd4f7eb41f679fb73a54923143c473c3a1d06093}

if (($# < 1)); then
    printf 'usage: %s <new directory> [commit]\n' "$0" >&2
    exit 2
fi
if [[ -e $1 ]]; then
    printf '%s exists already\n' "$1" >&2
    exit 1
fi
git init -q "$1" || exit $?
git -C "$1" fetch -q --depth 1 https://github.com/w3c/json-ld-api.git "$commit" || exit $?
# The files must keep their bytes on every system.
git -C "$1" -c core.autocrlf=false checkout -q FETCH_HEAD || exit $?
