#!/bin/sh
set -eu
cd "$(dirname "$0")"
dest="$HOME/.local/bin"
if [ "${1:-}" = --uninstall ]; then
    rm -f "$dest/ponteiro" "$dest/ponteirod-sessao-v1"
    exit 0
fi
if [ -f Cargo.toml ]; then
    cargo build --workspace --locked --release
    src="${CARGO_TARGET_DIR:-target}/release"
else
    src=.
fi
"$src/ponteirod-sessao-v1" --verificar-migracao
mkdir -p "$dest"
for tool in ponteiro ponteirod-sessao-v1; do
    install -m 755 "$src/$tool" "$dest/$tool"
done
printf '%s\n' "$dest/ponteiro"
