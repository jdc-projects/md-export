# GitHub setup

## Context

Repository settings that cannot come from code. Needs `gh`, signed in as an administrator. Run from the
repository root.

## Execution

```bash
R=repos/jdc-projects/md-export

gh repo edit jdc-projects/md-export --delete-branch-on-merge --allow-update-branch
gh repo edit jdc-projects/md-export --enable-secret-scanning
gh repo edit jdc-projects/md-export --enable-secret-scanning-push-protection
gh api -X PUT $R/actions/permissions -F enabled=true -f allowed_actions=all -F sha_pinning_required=true
gh api -X PUT $R/actions/permissions/workflow -f default_workflow_permissions=read \
  -F can_approve_pull_request_reviews=false
gh api -X PUT $R/vulnerability-alerts
gh api -X PUT $R/automated-security-fixes
gh api -X PUT $R/immutable-releases

# Create the branch and tag rules, or update them if they exist
for rules in .github/rulesets/*.json; do
  id=$(gh api $R/rulesets | jq --arg name "$(jq -r .name "$rules")" '.[] | select(.name == $name) | .id')
  if [ -n "$id" ]; then
    gh api -X PUT "$R/rulesets/$id" --input "$rules"
  else
    gh api -X POST $R/rulesets --input "$rules"
  fi
done
```

The branch rules let administrators merge a pull request that does not meet them, for when a check cannot run, such as
when GitHub has no macOS runners. Say why in a comment on the pull request:

```bash
gh pr merge <number> --squash --admin
```

## Validation

```bash
R=repos/jdc-projects/md-export
gh api $R/rules/branches/trunk --jq '.[].type'   # every rule in .github/rulesets/trunk.json
gh api $R/rulesets --jq '.[].name'               # one for each file in .github/rulesets
gh api $R/immutable-releases                     # enabled is true
gh api $R --jq '{delete_branch_on_merge, allow_update_branch, security_and_analysis}'
gh api $R/actions/permissions                    # sha_pinning_required is true
gh api $R/actions/permissions/workflow           # default_workflow_permissions is read
```

Secret scanning, push protection and Dependabot security updates show `enabled`.
