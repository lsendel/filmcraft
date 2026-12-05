#!/usr/bin/env bash
# Upstream-safe sync script for FilmCraft + Podcast Studio.
# Replays the `podcast-studio` branch cleanly on top of `upstream/main`,
# validates workspace layer boundaries, and rebuilds the release binaries.
set -euo pipefail

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
CRAFT_FONTS_DIR="${CRAFT_FONTS_DIR:-${HOME}/projects/craft-fonts}"
INSTALL_BIN_DIR="${INSTALL_BIN_DIR:-${HOME}/.local/bin}"

DRY_RUN=0
SKIP_BUILD=0
for arg in "$@"; do
  case "$arg" in
    --dry-run) DRY_RUN=1 ;;
    --skip-build) SKIP_BUILD=1 ;;
    *)
      echo "Unknown option: $arg" >&2
      echo "Usage: $0 [--dry-run] [--skip-build]" >&2
      exit 2
      ;;
  esac
done

cd "$REPO_DIR"

if [ -d .git/rebase-merge ] || [ -d .git/rebase-apply ]; then
  echo "Refusing to sync: a git rebase is already in progress. Run 'git rebase --abort' or finish it first." >&2
  exit 1
fi

if [ -n "$(git status --porcelain)" ]; then
  echo "Refusing to sync: working tree has uncommitted or untracked changes." >&2
  exit 1
fi

CURRENT_BRANCH="$(git rev-parse --abbrev-ref HEAD)"
if [ "$CURRENT_BRANCH" != "podcast-studio" ]; then
  echo "Expected branch 'podcast-studio', found '$CURRENT_BRANCH'." >&2
  exit 1
fi

echo "==> Fetching upstream/main..."
git fetch upstream main

AHEAD_UPSTREAM="$(git rev-list --count HEAD..upstream/main)"
LOCAL_COMMITS="$(git rev-list --count upstream/main..HEAD)"
echo "==> upstream/main is $AHEAD_UPSTREAM commit(s) ahead; podcast-studio has $LOCAL_COMMITS local commit(s)."

if [ "$DRY_RUN" -eq 1 ]; then
  echo "==> Dry run: verifying clean merge-tree against upstream/main (no mutation)..."
  if ! git merge-tree --write-tree HEAD upstream/main >/dev/null; then
    echo "Dry run failed: merge conflicts detected between HEAD and upstream/main." >&2
    exit 1
  fi
  echo "==> Merge-tree clean. Seam diff summary (upstream/main..HEAD):"
  git diff --stat upstream/main..HEAD
  exit 0
fi

if [ "$AHEAD_UPSTREAM" -gt 0 ]; then
  echo "==> Rebasing podcast-studio onto upstream/main..."
  if ! git rebase upstream/main; then
    git rebase --abort
    echo "Rebase onto upstream/main conflicted and was aborted cleanly. Resolve manually." >&2
    exit 1
  fi
else
  echo "==> Already up to date with upstream/main."
fi

echo "==> Verifying FilmCraft architecture layers..."
cargo xtask layers

if [ "$SKIP_BUILD" -eq 1 ]; then
  echo "==> --skip-build set; skipping cargo release build."
  exit 0
fi

if [ ! -d "$CRAFT_FONTS_DIR" ]; then
  echo "CRAFT_FONTS_DIR not found at $CRAFT_FONTS_DIR" >&2
  exit 1
fi

echo "==> Building release binaries (filmcraft + filmcraft-cli with whisper,neural-voices)..."
CA_BUNDLE="${CARGO_HTTP_CAINFO:-${CURL_CA_BUNDLE:-}}"
CARGO_ENV=(
  CARGO_NET_GIT_FETCH_WITH_CLI=true
  "CRAFT_FONTS_DIR=$CRAFT_FONTS_DIR"
)
if [ -n "$CA_BUNDLE" ]; then
  CARGO_ENV+=("CARGO_HTTP_CAINFO=$CA_BUNDLE")
fi

env "${CARGO_ENV[@]}" cargo build --release \
  -p filmcraft -p filmcraft-cli \
  --features filmcraft/whisper,filmcraft/neural-voices

mkdir -p "$INSTALL_BIN_DIR"
for bin in filmcraft filmcraft-cli; do
  src="$REPO_DIR/target/release/$bin"
  if [ ! -x "$src" ]; then
    echo "Expected built executable not found at $src" >&2
    exit 1
  fi
  tmp_link="$INSTALL_BIN_DIR/.${bin}.link.$$"
  ln -s "$src" "$tmp_link"
  mv -f "$tmp_link" "$INSTALL_BIN_DIR/$bin"
done

if [ "$(uname -s)" = "Darwin" ] && [ -x "$REPO_DIR/scripts/install-macos-app.sh" ]; then
  CRAFT_FONTS_DIR="$CRAFT_FONTS_DIR" "$REPO_DIR/scripts/install-macos-app.sh"
fi
echo "==> Done. Linked filmcraft and filmcraft-cli in $INSTALL_BIN_DIR"
