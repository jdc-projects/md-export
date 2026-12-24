# GitHub setup

## Context

Repository settings that cannot come from code. Needs `gh`, signed in as an administrator.

## Execution

```bash
R=repos/jdc-projects/md-export

gh repo edit jdc-projects/md-export --delete-branch-on-merge --allow-update-branch
gh api -X PUT $R/actions/permissions -F enabled=true -f allowed_actions=all -F sha_pinning_required=true
gh api -X PUT $R/actions/permissions/workflow -f default_workflow_permissions=read \
  -F can_approve_pull_request_reviews=false
gh api -X PUT $R/vulnerability-alerts
gh api -X PUT $R/automated-security-fixes

# Create the branch rules, or update them if they exist
id=$(gh api $R/rulesets --jq '.[] | select(.name == "trunk") | .id')
if [ -n "$id" ]; then
  gh api -X PUT "$R/rulesets/$id" --input .github/rulesets/trunk.json
else
  gh api -X POST $R/rulesets --input .github/rulesets/trunk.json
fi
```

## Validation

`gh api repos/jdc-projects/md-export/rules/branches/trunk --jq '.[].type'` lists every rule in
`.github/rulesets/trunk.json`.
