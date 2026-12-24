#!/usr/bin/env bash
set -euo pipefail

mode="${1:-fast}"
case "$mode" in fast|full) ;; *) echo "Usage: $0 fast|full" >&2; exit 2;; esac

for cmd in cargo python3 git; do
  command -v "$cmd" >/dev/null || { echo "Missing $cmd" >&2; exit 2; }
done

# Logs are private and OUTSIDE the worktree; do not publish them automatically.
umask 077
logroot="${XDG_STATE_HOME:-$HOME/.local/state}/werewolf-ai-gates"
mkdir -p "$logroot"
logdir="$(mktemp -d "$logroot/${mode}-XXXXXXXX")"
chmod 700 "$logdir"
echo "Mode: $mode; private complete logs: $logdir"

run() {
  local name="$1"; shift
  local log="$logdir/$name.log"
  printf '[RUN] %s\n' "$name"
  if "$@" >"$log" 2>&1; then
    echo "[PASS] $name"
  else
    local code=$?
    printf '[FAIL] %s exit=%d; log=%s\n' "$name" "$code" "$log" >&2
    tail -n 55 "$log" >&2
    exit 1
  fi
}

run fmt cargo fmt --all -- --check
run clippy cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
run tests cargo test --workspace --all-features --locked

if [[ "$mode" == full ]]; then
  run release-build cargo build --workspace --all-features --release --locked
  run python-tests python3 -B -m unittest discover -s tests/integration -p 'test_*.py'

  # The project explicitly documents these disposable integration gates.
  # No --keep-temp: they generate short-lived private keys.
  gates=(
    service_gate
    discovery_gate
    service_discovery_gate
    routed_fang_gate
    provider_gate
    governance_gate
    activation_gate
    sync_gate
    death_gate
    auto_sync_gate
  )
  for gate in "${gates[@]}"; do
    run "lab-${gate}" python3 -B "tests/integration/${gate}.py"
  done
fi

echo "[PASS] $mode verification; private logs: $logdir"
