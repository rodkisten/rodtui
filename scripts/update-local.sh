#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
printf '\n🦀 Updating rodtui\n'
git stash push -u -m "rodtui pre-update $(date +%Y-%m-%dT%H:%M:%S)"
git pull --ff-only
cargo fmt --all
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo build --release
install -Dm755 target/release/rodtui "$HOME/.local/bin/rodtui"
case ":$PATH:" in
  *":$HOME/.local/bin:"*) ;;
  *)
    for rc in "$HOME/.bashrc" "${ZDOTDIR:-$HOME}/.zshrc"; do
      if ! grep -Fq '# rodtui local bin' "$rc" 2>/dev/null; then
        printf '\n# rodtui local bin\nexport PATH="$HOME/.local/bin:$PATH"\n' >> "$rc"
      fi
    done
    printf '\nRun in your current shell: export PATH="$HOME/.local/bin:$PATH"\n'
    ;;
esac
"$HOME/.local/bin/rodtui" --version
printf '\n✓ Installed. Local changes remain in git stash.\n'
