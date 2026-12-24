#!/usr/bin/env bash

# Check the commit messages in a range. `cog check` needs a release tag, or
# includes the first commit of the repository, which has no type.
# Usage: check-commits.sh <base>..<head>

if (($# != 1)); then
    printf 'usage: %s <base>..<head>\n' "$0" >&2
    exit 2
fi
if ! commits=$(git rev-list --no-merges "$1"); then
    printf 'cannot list the commits in %s\n' "$1" >&2
    exit 2
fi
failed=0
for commit in $commits; do
    message=$(git log -1 --format=%B "$commit") || exit $?
    if ! cog verify "$message"; then
        printf '%s has no conventional commit message\n' "$commit" >&2
        failed=1
    fi
done
exit "$failed"
