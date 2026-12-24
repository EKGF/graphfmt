#!/usr/bin/env bash

# Fetch FIBO at the commit that the integration test was written against.
# Usage: fetch-fibo.sh <new directory> [commit]

commit=${2:-2d73435a4419b66b7c9f44cb9763e35fe8ac7890}

if (($# < 1)); then
    printf 'usage: %s <new directory> [commit]\n' "$0" >&2
    exit 2
fi
if [[ -e $1 ]]; then
    printf '%s exists already\n' "$1" >&2
    exit 1
fi
git init -q "$1" || exit $?
git -C "$1" fetch -q --depth 1 https://github.com/edmcouncil/fibo.git "$commit" || exit $?
# The files must keep their bytes on every system.
git -C "$1" -c core.autocrlf=false checkout -q FETCH_HEAD || exit $?
