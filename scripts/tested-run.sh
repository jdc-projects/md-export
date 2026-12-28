#!/bin/sh
# Finds a successful Release run of the pull request that became the checked out commit, if it tested exactly the same
# code and still has its archives. Prints `run=<its ID>`, or nothing, and then everything must be built again.
# All of it comes from GitHub's own records, except that the run built every platform, which the name of its archives says.
set -eu
commit=$(git rev-parse HEAD)
tree=$(git rev-parse 'HEAD^{tree}')
say() { echo "$*" >&2; }

# Each answer goes into a variable first, so that a failure of GitHub's stops this, rather than building for nothing.
# shellcheck disable=SC2016 # for jq to expand
find_merged() {
  COMMIT=$commit gh api "repos/$GH_REPO/commits/$commit/pulls" --jq \
    '.[] | select(.merge_commit_sha == env.COMMIT and .merged_at and .head.repo.full_name == env.GH_REPO) | "\(.head.sha) \(.merged_at)"'
}
merged=$(find_merged)
# This runs seconds after the merge, which GitHub may not have recorded yet.
for _ in 1 2 3 4 5 6; do
  [ -z "$merged" ] || break
  sleep 10
  merged=$(find_merged)
done
if [ -z "$merged" ]; then
  say "No pull request of this repository became $commit"
  exit
fi
head=${merged% *}
tested_tree=$(gh api "repos/$GH_REPO/git/commits/$head" --jq .tree.sha)
if [ "$tested_tree" != "$tree" ]; then
  say "The pull request's last commit, $head, holds other code than $commit"
  exit
fi
# Not one started since the merge, which would have been for another pull request with the same commit.
runs=$(MERGED=${merged#* } gh api \
  "repos/$GH_REPO/actions/workflows/release.yml/runs?event=pull_request&status=success&head_sha=$head" \
  --jq '.workflow_runs[] | select(.head_repository.full_name == env.GH_REPO and .created_at < env.MERGED).id')
for run in $runs; do
  kept=$(gh api "repos/$GH_REPO/actions/runs/$run/artifacts?name=release" --jq '[.artifacts[] | select(.expired | not)] | length')
  if [ "$kept" = 1 ]; then
    say "Publishing what https://github.com/$GH_REPO/actions/runs/$run built and tested"
    echo "run=$run"
    exit
  fi
done
say "No run of $head passed and still has its archives"
