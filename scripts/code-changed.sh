#!/bin/sh
# Says what differs from the commit $1: "code", else "website" for docs and examples that the website's tests try, else "documentation".
# What is not known to be one of the others is code.
set -eu
changed=documentation
# On another branch's changes, this would say nothing of those. The result stays if the base is changed to trunk later.
[ "${GITHUB_BASE_REF-}" = trunk ] || changed=code
# Both names of a file that was renamed. A failure here must not look like no changes.
files=$(git -c core.quotePath=false diff --no-renames --ignore-submodules=none --name-only "$1" HEAD)
while IFS= read -r file; do
  case $file in
    docs/*.md | README.md | .github/SECURITY.md | AGENTS.md | CHANGELOG.md | plugins/README.md | crates/md-export-tests/README.md) ;;
    website/docs/install.md) changed=code ;; # the install script's tests run its commands, on each system
    website/docs/* | website/tests/* | website/sidebars.ts | website/quote.mts | website/design/* | website/static/img/logo.svg | examples/*) [ "$changed" = code ] || changed=website ;;
    website/*) ;; # the static gates build it
    *) changed=code ;;
  esac
done << END
$files
END
echo "changed=$changed"
