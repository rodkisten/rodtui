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
# Verifica a capacidade real do executável, não apenas sua versão.
"$HOME/.local/bin/rodtui" layout --help >/dev/null
# Detecta executáveis concorrentes sem remover instalações do usuário.
export PATH="$HOME/.local/bin:$PATH"
hash -r
printf '\nExecutable: %s\n' "$(command -v rodtui)"
printf '\nFor your current Zsh: path=("$HOME/.local/bin" $path); rehash\n'

"$HOME/.local/bin/rodtui" --version
printf '\n✓ Installed. Local changes remain in git stash.\n'
