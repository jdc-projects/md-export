#!/bin/bash
# Installs what the config uses, and runs its jobs, with the trust that the workflow gives, for this step alone.
set -euo pipefail
fail() {
  echo "::error::$*"
  exit 1
}

case $RUN in true | false) ;; *) fail "run must be true or false, not $RUN" ;; esac
# Not --config, which would trust a config in the repository to add plugins, as a whole path would.
CONFIG=${CONFIG:-${MD_EXPORT_CONFIG-}}
case $CONFIG in
  /* | \\* | ?:*) fail "config must be a path from the top of the repository, such as docs/md-export.yaml, not $CONFIG" ;;
  "") unset MD_EXPORT_CONFIG ;;
  *) export MD_EXPORT_CONFIG=$CONFIG ;;
esac

# A runner of one's own keeps its user's settings, so trust in those would also hold for the next pull request.
own=$(mktemp -d "$RUNNER_TEMP/md-export.XXXXXX")
export XDG_CONFIG_HOME=$own
if [ "$RUNNER_OS" = Windows ]; then APPDATA=$(cygpath --windows "$own") && export APPDATA; fi
while IFS= read -r who; do
  who=${who%$'\r'}
  if [ -n "$who" ]; then md-export trust add -- "$who"; fi
done <<< "$TRUST"

if [ "$RUN" = true ] && [ -z "$CONFIG" ] && ! compgen -G "md-export.[yt]*ml" > /dev/null; then
  fail "there is no md-export.yaml at the top of the repository. Name the config with \`config\`"
fi

# What md-export prints may come from the document, and must not be a command to GitHub. It still finds the lines.
token=${own##*.}$RANDOM$RANDOM
echo "::stop-commands::$token"
trap 'echo "::$token::"' EXIT
md-export install --yes
if [ "$RUN" = true ]; then
  if [ -n "$JOB" ]; then md-export run -- "$JOB"; else md-export; fi
fi
