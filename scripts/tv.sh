#!/usr/bin/env bash
# Instala ou abre o launcher nas TVs indicadas, pelo nome cadastrado no ares-setup-device.
set -uo pipefail
cd "$(dirname "$0")/.."

ACTION=${1:-}
case "$ACTION" in install | launch) shift ;; *) echo "uso: scripts/tv.sh install|launch <tv> [<tv>...]" >&2; exit 2 ;; esac
if [ $# -eq 0 ]; then
  echo "Informe ao menos uma TV: npm run tv:$ACTION -- <tv> [<tv>...]" >&2
  echo "TVs cadastradas: ares-setup-device --list" >&2
  exit 2
fi

ID=$(node -p 'require("./appinfo.json").id')
IPK="dist/${ID}_$(node -p 'require("./appinfo.json").version')_arm.ipk"
if [ "$ACTION" = install ] && [ ! -f "$IPK" ]; then
  echo "$IPK não existe: rode npm run build" >&2
  exit 1
fi

# Uma TV desligada não impede as outras.
FAILED=()
for TV in "$@"; do
  echo "== $TV"
  if [ "$ACTION" = install ]; then ares-install -d "$TV" "$IPK"; else ares-launch -d "$TV" "$ID"; fi || FAILED+=("$TV")
done
if [ ${#FAILED[@]} -gt 0 ]; then
  echo "Falhou em: ${FAILED[*]}" >&2
  exit 1
fi
