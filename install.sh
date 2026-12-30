#!/usr/bin/env bash
# Repository installer. Run with no arguments to see the available operations.
set -euo pipefail
cd "$(dirname "$0")"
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
  all|ryvz|openctx|rtk|rtk-core|last30days|skill|hooks)
    exec python3 scripts/personal.py "$cmd" "$@"
    ;;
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
Full installation for the current user (Python 3.12+, Rust 1.94+)
./install.sh all                         Install all skills, ryvz, openctx, full RTK and last30days
                                         Hooks and provider settings are separate

Individual skills (default ~/.agents/skills)
./install.sh skill ID                    Install a skill and its required skills
./install.sh last30days                  Install the research skill and its CLI launcher

Project setup
./install.sh ryvz                        Build and install the ryvz CLI
./install.sh ryvz --features orchestrator  Include serve and work on Linux x86-64 or arm64
./install.sh hooks CLIENT                Install a user adapter for ryvz

Optional tools (run ryvz tools to check PATH)
./install.sh openctx                     Install the pinned openctx CLI
./install.sh rtk                         Install full RTK including its engine
./install.sh rtk-core                    Install the RTK hook core without the engine
./install.sh rtk-hooks CLIENT [--apply]  Preview or delegate user setup to RTK

Repository maintenance
./install.sh sources [all|NAME...]       Restore skill submodules only
./install.sh check [all|NAME...]         Verify skills (all also checks tool sources)
./install.sh outdated [all|NAME...]      Compare pinned revisions to upstream HEAD
./install.sh update [all|NAME...]        Stage reviewed candidates in a clean clone
HELP
    ;;
  *) echo "Unknown operation. Run ./install.sh help" >&2; exit 2;;
esac
