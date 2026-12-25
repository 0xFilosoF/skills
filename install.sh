#!/usr/bin/env bash
# Repository installer. Run with no arguments to see the available operations.
set -euo pipefail
cd "$(dirname "$0")"
root="$(pwd -P)"
prefix="${RYVZ_PREFIX:-$HOME/.local}"
case "$prefix" in /*) ;; *) echo "Use an absolute RYVZ_PREFIX" >&2; exit 2;; esac
export RYVZ_PREFIX="$prefix"
export PATH="$prefix/bin:$PATH"
export PYTHONDONTWRITEBYTECODE=1
cmd="${1:-help}"
if [[ $# -gt 0 ]]; then shift; fi
case "$cmd" in
  sources) exec python3 scripts/sources.py fetch "$@" ;;
  check|outdated|update) exec python3 scripts/sources.py "$cmd" "$@" ;;
  ryvz)
    [[ $# -eq 0 ]] || { echo "Run one install command at a time." >&2; exit 2; }
    python3 scripts/sources.py fetch
    cargo install --locked --root "$prefix" --path "$root"
    printf 'Add %s/bin to your PATH if needed.\n' "$prefix"
    ;;
  openctx|rtk|rtk-core)
    [[ $# -eq 0 ]] || { echo "Run one install command at a time." >&2; exit 2; }
    tool="${cmd%-core}"
    stage="$(mktemp -d "${TMPDIR:-/tmp}/ryvz-tool-XXXXXXXX")"
    trap 'rm -rf -- "$stage"' EXIT
    python3 scripts/sources.py prepare-tool "$tool" "$stage"
    if [[ "$cmd" == rtk-core ]]; then set -- --no-default-features; fi
    if [[ "$cmd" == rtk ]]; then
      echo "Full RTK includes rtk-engine. Review the engine license before distribution."
    fi
    cargo install --locked --root "$prefix" --path "$stage" --bin "$tool" "$@"
    printf 'Add %s/bin to your PATH if needed.\n' "$prefix"
    ;;
  last30days|skill|hooks) exec python3 scripts/personal.py "$cmd" "$@" ;;
  rtk-hooks)
    [[ $# -eq 1 || ( $# -eq 2 && "$2" == --apply ) ]] || { echo 'rtk-hooks CLIENT [--apply]' >&2; exit 2; }
    case "$1" in
      opencode)
        if [[ "${2:-}" == --apply ]]; then
          echo "This RTK build configures Claude Code too. Review the preview and use rtk-hooks opencode+claude --apply to opt into both." >&2
          exit 2
        fi
        flags=(--opencode);;
      opencode+claude) flags=(--opencode);;
      codex|copilot|gemini) flags=("--$1");;
      github-copilot) flags=(--copilot);;
      gemini-cli) flags=(--gemini);;
      claude|claude-code) flags=(--agent claude);;
      cursor|pi|antigravity) flags=(--agent "$1");;
      *) echo "Unsupported RTK client" >&2; exit 2;;
    esac
    if [[ "${2:-}" != --apply ]]; then flags+=(--dry-run); fi
    exec rtk init -g "${flags[@]}"
    ;;
  help|-h|--help)
    cat <<'HELP'
Start here
./install.sh ryvz                        Build and install ryvz with built-in skills

Optional tools (run ryvz tools to check PATH)
./install.sh openctx                     Install the pinned openctx CLI
./install.sh rtk                         Install full RTK including its engine
./install.sh rtk-core                    Install the RTK hook core without the engine
./install.sh rtk-hooks CLIENT [--apply]  Preview or delegate user setup to RTK

Personal skills and adapters
./install.sh last30days                  Install one user skill and its CLI launcher
./install.sh skill ID                    Install a standalone user skill
./install.sh hooks CLIENT                Install a user adapter for ryvz

Repository maintenance
./install.sh sources [all|NAME...]       Restore skill submodules only
./install.sh check [all|NAME...]         Verify skills (all also checks tool sources)
./install.sh outdated [all|NAME...]      Compare pinned revisions to upstream HEAD
./install.sh update [all|NAME...]        Stage reviewed candidates in a clean clone
HELP
    ;;
  *) echo "Unknown operation. Run ./install.sh help" >&2; exit 2;;
esac
