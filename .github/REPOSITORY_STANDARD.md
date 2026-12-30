# Repository workflow and access standard

Baseline for `hmziqrs/easyquran`. Pull-request CI runs automatically, while registry writes, deployments, signing keys, and release publishing stay behind privileged triggers and default-branch environment boundaries.

## Trust boundaries

- Fork pull requests are untrusted. `pull_request` workflows run with a read-only token and no repository or environment secrets. Returning contributors run automatically; first-time contributors require one maintainer approval once.
- Same-repository branches are trusted because only collaborators with write access can push them. Agents and external contributors open pull requests from forks, never from branches in the upstream repository.
- Never use `pull_request_target` or check out untrusted pull-request code in a job with secrets.
- `push` to `master`, maintainer-owned `v*` tags, `schedule`, and `workflow_dispatch` are privileged triggers. Only jobs on those triggers may reach registry write tokens, signing keys, or deployment credentials.

## Repository settings

| Setting                | Value                                                                                                         |
| ---------------------- | ------------------------------------------------------------------------------------------------------------- |
| Merge methods          | Merge commit enabled; squash and rebase disabled                                                              |
| Default workflow token | Read-only; allow Actions to approve pull requests: off                                                        |
| Fork pull requests     | Require approval for first-time contributors                                                                  |
| Allowed actions        | Selected: GitHub-owned actions plus explicit third-party allowlist; verified marketplace off                  |
| Environments           | `production` (Dokploy deploy) with custom branch policies allowing only `master`                              |
| Default-branch ruleset | Block deletion and non-fast-forward, require the `gate-web-*` and `gate-rust` checks, admin bypass for emergencies  |
| Credentials            | Deploy and signing secrets stored as environment secrets where possible, never exposed to `pull_request` jobs |

For private repositories, set fork pull-request workflows to run, disable sending write tokens, secrets and variables, and enable approval for fork pull-request workflows.

## Workflow rules

- Declare minimal top-level permissions (`contents: read`). Grant write scopes (`packages: write`, `contents: write`, `actions: write`) only on the specific privileged job that needs them.
- Set `persist-credentials: false` on every `actions/checkout` step.
- Never interpolate event fields (`github.event.*`, `github.ref_name`, `inputs.*`) directly into `run:`. Pass them through `env:` so pull-request or tag text cannot become shell syntax.
- Pin every action (GitHub-owned and third-party) to a full 40-character commit SHA. Keep shared actions (`actions/checkout`, `actions/cache`, `actions/upload-artifact`, `actions/download-artifact`, `oven-sh/setup-bun`, `dtolnay/rust-toolchain`, `Swatinem/rust-cache`, `native-shell/setup-nsh`, `kunobi-ninja/kache-action`) on the exact same SHA across every workflow.
- Reuse `.github/actions/setup-web` for Bun (the `packageManager` version in `package.json`, matching `deploy/Dockerfile.web`), frozen-lockfile install, and Bun cache across web CI/build jobs.
- Image build jobs export image tars without registry credentials; only `publish` holds `packages: write`, and it never runs for `pull_request` events.
- Deploy jobs declare `environment: production`, guard on `refs/heads/master`, share a concurrency group, and verify `$GITHUB_SHA` is still the tip of `master` before firing Dokploy so superseded runs never deploy.
- Native releases run on maintainer-owned `v*` tags or `workflow_dispatch`, verify `native-ci.yml` passed on the exact `$GITHUB_SHA`, upload all assets to a draft release first, and publish last.
- Set `timeout-minutes` on every job.
- Daily `cache-sweep.yml` deletes Actions caches unused for more than 5 days, keeps the newest 3 Bun install caches and the newest Rust and kache cache per job, and fails when a delete fails. It replaces any need for `pull_request_target`.

## Applying repository settings

```sh
OWNER=hmziqrs
REPO=easyquran
DEFAULT_BRANCH=master

gh api -X PATCH "repos/$OWNER/$REPO" --input - <<'EOF'
{"allow_merge_commit":true,"allow_squash_merge":false,"allow_rebase_merge":false}
EOF

gh api -X PUT "repos/$OWNER/$REPO/actions/permissions" --input - <<'EOF'
{"enabled":true,"allowed_actions":"selected","sha_pinning_required":true}
EOF

gh api -X PUT "repos/$OWNER/$REPO/actions/permissions/selected-actions" --input - <<'EOF'
{"github_owned_allowed":true,"verified_allowed":false,"patterns_allowed":["dtolnay/rust-toolchain@*","Swatinem/rust-cache@*","oven-sh/setup-bun@*","docker/setup-buildx-action@*","docker/metadata-action@*","docker/build-push-action@*","docker/login-action@*","native-shell/setup-nsh@*","kunobi-ninja/kache-action@*","taiki-e/install-action@*"]}
EOF

gh api -X PUT "repos/$OWNER/$REPO/actions/permissions/workflow" --input - <<'EOF'
{"default_workflow_permissions":"read","can_approve_pull_request_reviews":false}
EOF

gh api -X PUT "repos/$OWNER/$REPO/actions/permissions/fork-pr-contributor-approval" --input - <<'EOF'
{"approval_policy":"first_time_contributors"}
EOF

for env in production; do
  gh api -X PUT "repos/$OWNER/$REPO/environments/$env" --input - >/dev/null <<'EOF'
{"deployment_branch_policy":{"protected_branches":false,"custom_branch_policies":true}}
EOF
  gh api -X POST "repos/$OWNER/$REPO/environments/$env/deployment-branch-policies" --input - >/dev/null <<EOF
{"name":"$DEFAULT_BRANCH","type":"branch"}
EOF
done
```
