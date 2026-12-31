# GitHub setup

## Context

Repository settings that cannot come from code. Needs `gh`, signed in as an administrator. Run from the
repository root.

## Execution

```bash
R=repos/jdc-projects/md-export

gh repo edit jdc-projects/md-export --delete-branch-on-merge --allow-update-branch
gh repo edit jdc-projects/md-export --homepage https://md-export.jdc-projects.dev/ \
  --description "Convert Markdown to PDF, Word, HTML and PNG, with diagrams, charts, maths and designs built in. Plugins add more, other formats too. One download, no browser or LaTeX." \
  --add-topic cli,charts,diagrams,document-conversion,docx,html,markdown,markdown-converter,markdown-to-docx,markdown-to-html,markdown-to-pdf,math,mermaid,pdf,pdf-generation,plugins,png,rust,typst,word
gh repo edit jdc-projects/md-export --enable-secret-scanning
gh repo edit jdc-projects/md-export --enable-secret-scanning-push-protection
gh api -X PUT $R/actions/permissions -F enabled=true -f allowed_actions=all -F sha_pinning_required=true
gh api -X PUT $R/actions/permissions/workflow -f default_workflow_permissions=read \
  -F can_approve_pull_request_reviews=false
gh api -X PUT $R/vulnerability-alerts
gh api -X PUT $R/automated-security-fixes
gh api -X PUT $R/immutable-releases
gh api -X PUT $R/private-vulnerability-reporting

# The website. Its domain points at jdc-projects.github.io, through Cloudflare's proxy in Full (strict) mode. Cloudflare has the
# domain's certificate and GitHub has none for it, so GitHub cannot enforce HTTPS:
# "Always Use HTTPS" in Cloudflare does, under SSL/TLS, Edge Certificates.
gh api $R/pages >/dev/null 2>&1 || gh api -X POST $R/pages -f build_type=workflow
gh api -X PUT $R/pages -f build_type=workflow -f cname=md-export.jdc-projects.dev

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

The Homebrew tap and the Scoop bucket can hold other projects too. What is on their `main` reaches users at once, so each has a rule,
in its own `.github/rulesets/main.json`: a pull request whose tests pass, or a release's key. **Such a key can change every package
there**, not only its project's, so give one only to a project that is trusted with all of them.

```bash
for name in homebrew-tap scoop-bucket; do
  R=repos/jdc-projects/$name
  gh repo edit jdc-projects/$name --delete-branch-on-merge --allow-update-branch --enable-projects=false \
    --enable-merge-commit=false --enable-rebase-merge=false
  gh repo edit jdc-projects/$name --enable-secret-scanning
  gh repo edit jdc-projects/$name --enable-secret-scanning-push-protection
  gh api -X PUT $R/actions/permissions -F enabled=true -f allowed_actions=all -F sha_pinning_required=true
  gh api -X PUT $R/vulnerability-alerts
  gh api -X PUT $R/automated-security-fixes
  gh api -X PUT $R/private-vulnerability-reporting
  id=$(gh api $R/rulesets --jq '.[] | select(.name == "main") | .id')
  gh api $R/contents/.github/rulesets/main.json -H "Accept: application/vnd.github.raw" |
    gh api -X "$([ -n "$id" ] && echo PUT || echo POST)" "$R/rulesets${id:+/$id}" --input -
done
```

The release workflow writes to the Homebrew tap and the Scoop bucket, each with a key of its own that only `trunk` can
use. This makes both keys, or replaces them:

```bash
R=repos/jdc-projects/md-export
TITLE="md-export's release workflow"
only_trunk() { # lets nothing else use an environment's secrets
  gh api -X PUT "$R/environments/$1" --input - \
    <<<'{"deployment_branch_policy":{"protected_branches":false,"custom_branch_policies":true}}'
  policies=$R/environments/$1/deployment-branch-policies
  for id in $(gh api "$policies" --jq '.branch_policies[] | select(.name != "trunk" or .type != "branch") | .id'); do
    gh api -X DELETE "$policies/$id"
  done
  gh api "$policies" --jq '.branch_policies[].name' | grep -qxF trunk || gh api -X POST "$policies" -f name=trunk -f type=branch
}
while read -r environment repository secret; do
  only_trunk $environment

  folder=$(mktemp -d)
  ssh-keygen -q -t ed25519 -N "" -C "$TITLE" -f "$folder/key"
  old=$(gh api repos/$repository/keys --jq ".[] | select(.title == \"$TITLE\") | .id")
  gh repo deploy-key add "$folder/key.pub" -R $repository --allow-write --title "$TITLE"
  gh secret set "$secret" -R jdc-projects/md-export --env $environment <"$folder/key"
  for id in $old; do gh api -X DELETE repos/$repository/keys/$id; done
  rm -r "${folder:?}"
done <<'EOF'
homebrew jdc-projects/homebrew-tap HOMEBREW_TAP_KEY
scoop jdc-projects/scoop-bucket SCOOP_BUCKET_KEY
EOF
```

It also signs the index of the Linux packages, with a key whose only other copy is in the maintainer's password manager. If
GitHub loses the secret, set it again from there. **Do not make a new key** unless this one is lost or stolen: everybody who
installed with `apt` or `dnf` would have to trust the new one by hand. This sets it from a file, which you then delete:

```bash
R=repos/jdc-projects/md-export
only_trunk linux # from above
gh secret set LINUX_SIGNING_KEY -R jdc-projects/md-export --env linux <"<file>"
```

A new key also needs its public half in `website/static/linux`, in both `md-export.asc` and `md-export.sources`, and its last
16 digits in the website's page on installing.

The branch rules let administrators merge a pull request that does not meet them, for when a check cannot run, such as
when GitHub has no macOS runners. Say why in a comment on the pull request:

```bash
gh pr merge <number> --squash --admin
```

## Validation

```bash
R=repos/jdc-projects/md-export
curl -sI http://md-export.jdc-projects.dev/ | grep -i ^location # the same address with https
gh api $R/rules/branches/trunk --jq '.[].type'   # every rule in .github/rulesets/trunk.json
gh api $R/rulesets --jq '.[].name'               # one for each file in .github/rulesets
gh api $R --jq '{description, homepage, topics}'
gh api $R/immutable-releases                     # enabled is true
gh api $R/private-vulnerability-reporting        # enabled is true
gh api $R/environments/github-pages/deployment-branch-policies --jq '.branch_policies[].name' # only trunk
for name in homebrew scoop linux; do            # only the branch trunk, and one secret each
  gh api $R/environments/$name/deployment-branch-policies --jq '.branch_policies[] | [.name, .type]'
  gh api $R/environments/$name/secrets --jq '.secrets[].name'
done
gh api $R/pages --jq '{cname, build_type}'        # the domain and workflow
gh api $R --jq '{delete_branch_on_merge, allow_update_branch, security_and_analysis}'
gh api $R/actions/permissions                    # sha_pinning_required is true
gh api $R/actions/permissions/workflow           # default_workflow_permissions is read
```

`jdc-projects.dev` is verified in the organisation's Pages settings, so that nobody else can claim a name in it. Keep its TXT record.

Secret scanning, push protection and Dependabot security updates show `enabled`.
