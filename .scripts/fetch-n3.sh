#!/usr/bin/env bash

# Fetch the W3C tests for Notation3 at the commit that the test was written
# against.
# Usage: fetch-n3.sh <new directory> [commit]

commit=${2:-1d29dea774d3e5a97883ebbc8ab033a176ac11b5}

if (($# < 1)); then
    printf 'usage: %s <new directory> [commit]\n' "$0" >&2
    exit 2
fi
if [[ -e $1 ]]; then
    printf '%s exists already\n' "$1" >&2
    exit 1
fi
git init -q "$1" || exit $?
git -C "$1" fetch -q --depth 1 https://github.com/w3c/N3.git "$commit" || exit $?
# The files must keep their bytes on every system.
git -C "$1" -c core.autocrlf=false checkout -q FETCH_HEAD || exit $?
