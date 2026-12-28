#!/bin/bash
# Trusts who the workflow says, installs what the config uses, and runs its jobs.
set -euo pipefail
case $RUN in
  true | false) ;;
  *)
    echo "::error::run must be true or false, not $RUN"
    exit 1
    ;;
esac
# Not --config, which would trust a config in the repository to add plugins.
if [ -n "$CONFIG" ]; then export MD_EXPORT_CONFIG=$CONFIG; fi

while IFS= read -r who; do
  who=${who%$'\r'}
  if [ -n "$who" ]; then md-export trust add -- "$who"; fi
done <<< "$TRUST"
md-export install --yes
if [ "$RUN" = true ]; then
  if [ -n "$JOB" ]; then md-export run -- "$JOB"; else md-export; fi
fi
