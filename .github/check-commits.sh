#!/bin/bash
# Checks every commit in BASE..HEAD: Conventional Commits subject, no AI
# attribution, and a signature GitHub can verify. Needs gh and GH_TOKEN.
# Usage: check-commits.sh BASE HEAD
set -euo pipefail
range="$1..$2"
pattern='^(build|chore|ci|docs|feat|fix|perf|refactor|revert|style|test)(\([a-z0-9-]+\))?!?: [^ ].*[^.]$'
bad=0
for sha in $(git rev-list --no-merges --reverse "$range"); do
    subject=$(git log -1 --format=%s "$sha")
    problems=()
    [[ $subject =~ $pattern ]] || problems+=("subject is not a Conventional Commit")
    [ "${#subject}" -le 100 ] || problems+=("subject is longer than 100 characters")
    if git log -1 --format=%b "$sha" | grep -qiE '^co-authored-by:.*(claude|anthropic|openai|copilot|gemini)'; then
        problems+=("contains an AI attribution line")
    fi
    reason=$(gh api "repos/$GITHUB_REPOSITORY/commits/$sha" --jq '.commit.verification.reason')
    [ "$reason" = valid ] || problems+=("signature is not verified ($reason)")
    if [ "${#problems[@]}" -gt 0 ]; then
        bad=1
        printf 'FAIL  %s  %s\n' "${sha:0:7}" "$subject"
        printf '      %s\n' "${problems[@]}"
    else
        printf 'ok    %s  %s\n' "${sha:0:7}" "$subject"
    fi
done
exit "$bad"
