#!/usr/bin/env sh
# Instala o binário "rod" a partir da main preservando o trabalho local.
#
# Compatibilidade:
# - bash
# - zsh
# - shells POSIX usados para executar o script
#
# Variáveis opcionais:
#   ROD_REPO_DIR       Diretório do repositório. Padrão: ~/code/rodtui
#   ROD_INSTALL_DIR    Diretório do binário. Padrão: ~/.local/bin
#   ROD_SKIP_TESTS=1   Pula os testes da RodLang.
#   ROD_NO_PULL=1      Não atualiza a main antes do build.
#
# O script usa um stash temporário com arquivos rastreados e não rastreados.
# Isso é mais completo que "git pull --autostash", que não inclui untracked.

set -eu

REPOSITORY_URL="https://github.com/rodkisten/rodtui.git"
REPOSITORY_DIR="${ROD_REPO_DIR:-$HOME/code/rodtui}"
INSTALL_DIR="${ROD_INSTALL_DIR:-$HOME/.local/bin}"
BINARY_PATH="$INSTALL_DIR/rod"
TREE_SITTER_VERSION="0.25.10"
STASH_CREATED=0
STASH_BEFORE=""
RESTORED=0

say() {
  printf '\n🦀 %s\n' "$*"
}

fail() {
  printf '\n✕ %s\n' "$*" >&2
  exit 1
}

require_command() {
  command -v "$1" >/dev/null 2>&1 || fail "Comando obrigatório não encontrado: $1"
}

# Restaura o stash temporário criado por este instalador.
# Em caso de conflito, o Git mantém o stash para recuperação manual.
restore_stash() {
  if [ "$STASH_CREATED" -eq 1 ] && [ "$RESTORED" -eq 0 ]; then
    RESTORED=1
    say "Restaurando alterações locais"
    if ! git stash pop --index >/dev/null; then
      printf '\n⚠ Não foi possível reaplicar tudo automaticamente.\n' >&2
      printf 'O stash foi preservado. Veja com: git stash list\n' >&2
      return 1
    fi
  fi
}

# O trap protege o trabalho local mesmo quando build ou teste falham.
cleanup() {
  status=$?
  # Desarma primeiro para o exit abaixo não disparar o mesmo trap novamente.
  trap - EXIT HUP INT TERM
  restore_stash || status=1
  exit "$status"
}

trap cleanup EXIT HUP INT TERM

require_command git
require_command cargo
require_command install
require_command mkdir

# A gramática da RodLang é gerada no build e depende do CLI compatível.
# Instalamos pelo Cargo para não depender de Node/npm nem de permissões globais.
ensure_tree_sitter() {
  if command -v tree-sitter >/dev/null 2>&1; then
    current_version="$(tree-sitter --version 2>/dev/null || true)"
    case "$current_version" in
      *"$TREE_SITTER_VERSION"*) return 0 ;;
    esac
  fi

  say "Instalando tree-sitter-cli $TREE_SITTER_VERSION"
  cargo install tree-sitter-cli --version "$TREE_SITTER_VERSION" --locked
}

ensure_tree_sitter

# Clona apenas quando o checkout ainda não existe.
if [ ! -d "$REPOSITORY_DIR/.git" ]; then
  say "Clonando RodTUI em $REPOSITORY_DIR"
  mkdir -p "$(dirname "$REPOSITORY_DIR")"
  git clone "$REPOSITORY_URL" "$REPOSITORY_DIR"
fi

say "Entrando no repositório"
cd "$REPOSITORY_DIR"

# Guardamos inclusive arquivos untracked para o pull nunca atropelar
# experimentos locais do usuário.
if [ -n "$(git status --porcelain)" ]; then
  STASH_BEFORE="$(git rev-parse -q --verify refs/stash 2>/dev/null || true)"
  say "Auto Stash Maroto™ preservando alterações locais"
  git stash push --include-untracked --message "rod-installer-autostash-$$" >/dev/null
  STASH_AFTER="$(git rev-parse -q --verify refs/stash 2>/dev/null || true)"
  if [ "$STASH_AFTER" != "$STASH_BEFORE" ]; then
    STASH_CREATED=1
  fi
fi

if [ "${ROD_NO_PULL:-0}" != "1" ]; then
  say "Sincronizando a branch main"
  git fetch origin main
  git switch main
  # --autostash permanece habilitado como segunda proteção para alterações
  # que possam surgir entre o stash explícito e o pull.
  git pull --rebase --autostash origin main
fi

say "Compilando rod em release"
cargo build --release --bin rod

if [ "${ROD_SKIP_TESTS:-0}" != "1" ]; then
  say "Executando testes da RodLang"
  cargo test --manifest-path crates/rodlang/Cargo.toml
fi

say "Instalando em $BINARY_PATH"
mkdir -p "$INSTALL_DIR"
install -m 0755 target/release/rod "$BINARY_PATH"

# Registra ~/.local/bin nos shells interativos mais comuns.
# O bloco é idempotente para não poluir os arquivos a cada atualização.
ensure_path() {
  rc_file="$1"
  marker="# >>> rod installer >>>"

  [ -e "$rc_file" ] || : > "$rc_file"

  if ! grep -Fq "$marker" "$rc_file" 2>/dev/null; then
    cat >> "$rc_file" <<'EOF'

# >>> rod installer >>>
# Mantém os binários locais disponíveis em novas sessões do shell.
case ":$PATH:" in
  *":$HOME/.local/bin:"*) ;;
  *) export PATH="$HOME/.local/bin:$PATH" ;;
esac
# <<< rod installer <<<
EOF
  fi
}

if command -v zsh >/dev/null 2>&1 || [ -f "$HOME/.zshrc" ]; then
  ensure_path "$HOME/.zshrc"
fi

if command -v bash >/dev/null 2>&1 || [ -f "$HOME/.bashrc" ]; then
  ensure_path "$HOME/.bashrc"
fi

# Restaura antes da mensagem final para confirmar que o checkout voltou
# ao estado de trabalho do usuário.
restore_stash
trap - EXIT HUP INT TERM

say "Instalação concluída"
printf 'Binário: %s\n' "$BINARY_PATH"
printf 'Versão: '
"$BINARY_PATH" --version

printf '\nPara esta sessão atual, rode:\n'
printf '  export PATH="$HOME/.local/bin:$PATH"; hash -r\n'
