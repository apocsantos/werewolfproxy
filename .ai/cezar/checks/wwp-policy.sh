#!/usr/bin/env bash
set -euo pipefail

# Guard the default *routine* development workflow. These paths require a
# separate, explicit owner-approved procedure, not autonomous patching.
# Check base..HEAD, index, worktree and untracked additions.
base_ref="${WWP_BASE_REF:-origin/main}"
if ! git rev-parse --verify "$base_ref" >/dev/null 2>&1; then
  echo "Cannot identify base ref $base_ref; fetch origin first." >&2
  exit 2
fi
base="$(git merge-base HEAD "$base_ref")"
mapfile -d '' -t changed < <(
  {
    git diff --name-only -z "$base" HEAD
    git diff --name-only -z HEAD
    git ls-files --others --exclude-standard -z
  } | sort -zu
)

blocked=0
for path in "${changed[@]}"; do
  case "$path" in
    Cargo.toml|Cargo.lock|*/Cargo.toml|.github/*|contracts/*|packaging/*|install.sh|SECURITY.md|KNOWN_LIMITATIONS.md|docs/V1_*|docs/STAGE*|docs/STATUS.md|.ai/cezar/*|scripts/*)
      printf 'OWNER-APPROVAL REQUIRED (protected path): %s\n' "$path" >&2
      blocked=1
      ;;
  esac
done
if [[ "$blocked" -ne 0 ]]; then
  echo 'Use a separately approved security/release/dependency workflow.' >&2
  exit 2
fi
printf 'Policy OK: %d changed paths checked\n' "${#changed[@]}"
