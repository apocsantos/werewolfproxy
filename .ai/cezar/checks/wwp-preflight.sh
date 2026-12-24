#!/usr/bin/env bash
set -euo pipefail

for cmd in git rustc cargo python3; do
  command -v "$cmd" >/dev/null || { echo "Missing prerequisite: $cmd"; exit 2; }
done
[[ -f Cargo.toml && -f Cargo.lock && -f docs/STATUS.md ]] || {
  echo 'Not a WerewolfProxy checkout'; exit 2;
}

branch="$(git branch --show-current)"
[[ -n "$branch" && "$branch" != main && "$branch" != master ]] || {
  echo "Refusing to run on main/master or detached HEAD: '${branch}'"; exit 2;
}

# The orchestrator must use a new, clean task worktree. Ignored build output is OK.
if [[ -n "$(git status --porcelain --untracked-files=normal)" ]]; then
  echo 'Task worktree is not clean before implementation.'
  git status --short
  exit 2
fi

echo "Ready: $branch, $(git rev-parse --short HEAD), isolated checkout expected"
