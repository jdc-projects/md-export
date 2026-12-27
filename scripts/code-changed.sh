#!/bin/sh
# Says whether anything but documentation differs from the commit $1. What is not known to be documentation is not.
set -eu
code=false
# On another branch's changes, this would say nothing of those. The result stays if the base is changed to trunk later.
[ "${GITHUB_BASE_REF-}" = trunk ] || code=true
# Both names of a file that was renamed. A failure here must not look like no changes.
files=$(git -c core.quotePath=false diff --no-renames --ignore-submodules=none --name-only "$1" HEAD)
while IFS= read -r file; do
  case $file in
    docs/*.md | README.md | SECURITY.md | AGENTS.md | CHANGELOG.md | plugins/README.md | crates/md-export-tests/README.md) ;;
    website/docs/* | website/tests/*) code=true ;; # the tests try what these say
    website/*) ;; # the static gates build it
    *) code=true ;;
  esac
done << END
$files
END
echo "code=$code"
