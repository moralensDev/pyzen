#!/usr/bin/env bash
# Instala/desinstala la integración de Pyzen en PyCharm mediante un bundle TextMate.
#
# Investigado sobre PyCharm Community 2026.2.3 (build 262.10968.92, snap):
# el plugin TextMate incluido consume bundles con el mismo formato que la
# extensión de VS Code (`package.json` con `contributes.languages/grammars`
# y `syntaxes/*.tmLanguage.json`) y los registra en
# `<config>/options/textmate.xml`.
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
bundle_src="${repo_root}/editors/vscode-pyzen"
data_home="${XDG_DATA_HOME:-${HOME}/.local/share}"
bundle_dst="${data_home}/pyzen/textmate/Pyzen"

detect_pycharm_config() {
    local jetbrains_dir="${XDG_CONFIG_HOME:-${HOME}/.config}/JetBrains"
    if [[ -d "${jetbrains_dir}" ]]; then
        local latest=""
        latest="$(find "${jetbrains_dir}" -maxdepth 1 -mindepth 1 -type d \
            \( -name 'PyCharm20*' -o -name 'PyCharmCE20*' \) \
            | sed -E 's#.*/PyCharm(CE)?([0-9.]+)$#\2\t&#' \
            | sort -V \
            | tail -n 1 \
            | cut -f2- || true)"
        if [[ -n "${latest}" ]]; then
            printf '%s\n' "${latest}"
            return 0
        fi
    fi
    printf '%s\n' "${jetbrains_dir}/PyCharm2026.2"
}

config_root="${PYCHARM_CONFIG:-$(detect_pycharm_config)}"
textmate_xml="${config_root}/options/textmate.xml"

dry_run=0
register=1
uninstall=0
for arg in "$@"; do
    case "${arg}" in
        --dry-run) dry_run=1 ;;
        --no-register) register=0 ;;
        --uninstall) uninstall=1 ;;
        -h | --help)
            echo "uso: $0 [--dry-run] [--no-register] [--uninstall]"
            echo "  PYCHARM_CONFIG  directorio de configuración (por defecto autodetecta la versión más reciente en ~/.config/JetBrains/PyCharm*)"
            exit 0
            ;;
        *)
            echo "opción desconocida: ${arg}" >&2
            exit 2
            ;;
    esac
done

if [[ "${uninstall}" -eq 1 ]]; then
    if [[ "${dry_run}" -eq 1 ]]; then
        echo "[dry-run] borraría ${bundle_dst} y su entrada en ${textmate_xml}"
        exit 0
    fi
    rm -rf "${bundle_dst}"
    if [[ -f "${textmate_xml}" ]] && command -v python3 >/dev/null 2>&1; then
        python3 - "${textmate_xml}" "${bundle_dst}" <<'PY'
import json, re, sys
from pathlib import Path
xml_path, bundle = Path(sys.argv[1]), sys.argv[2]
text = xml_path.read_text()
match = re.search(r"<!\[CDATA\[(.*?)\]\]>", text, re.S)
data = json.loads(match.group(1)) if match else {}
data.pop(bundle, None)
replacement = "<![CDATA[" + json.dumps(data, ensure_ascii=False, indent=2) + "]]>"
xml_path.write_text(text[: match.start()] + replacement + text[match.end() :])
print(f"eliminada la entrada de {bundle} en {xml_path}")
PY
    fi
    echo "Desinstalado. Reinicia PyCharm."
    exit 0
fi

echo "Bundle de origen: ${bundle_src}"
echo "Destino:           ${bundle_dst}"
echo "Config de PyCharm: ${config_root}"

if [[ "${dry_run}" -eq 1 ]]; then
    echo "[dry-run] copiaría package.json, syntaxes/ y language-configuration.json"
    echo "[dry-run] registraría ${bundle_dst} en ${textmate_xml}"
    exit 0
fi

mkdir -p "${bundle_dst}/syntaxes"
cp "${bundle_src}/package.json" "${bundle_dst}/package.json"
cp "${bundle_src}/language-configuration.json" "${bundle_dst}/language-configuration.json"
cp "${bundle_src}"/syntaxes/*.json "${bundle_dst}/syntaxes/"
echo "Bundle copiado."

if [[ "${register}" -eq 0 ]]; then
    echo "No se registra el bundle (--no-register). Añádelo manualmente en"
    echo "  Settings > Editor > TextMate Bundles > + > ${bundle_dst}"
    exit 0
fi

if [[ ! -f "${textmate_xml}" ]]; then
    echo "No existe ${textmate_xml}; abre PyCharm una vez o registra el bundle manualmente:" >&2
    echo "  Settings > Editor > TextMate Bundles > + > ${bundle_dst}" >&2
    exit 1
fi

ide_running() {
    # `pgrep -f pycharm` also matches this installer's own path
    # (`editors/pycharm-pyzen/install.sh`), so filter those lines out.
    pgrep -af 'pycharm' 2>/dev/null | grep -v -E 'install\.sh|pycharm-pyzen|pgrep' | grep -q .
}

if [[ "${PYZEN_SKIP_IDE_CHECK:-0}" -eq 0 ]] && ide_running; then
    echo "PyCharm está en ejecución: ciérralo y vuelve a ejecutar este script," >&2
    echo "o registra el bundle en Settings > Editor > TextMate Bundles." >&2
    exit 1
fi

if ! command -v python3 >/dev/null 2>&1; then
    echo "python3 no disponible para fusionar textmate.xml. Añade a mano:" >&2
    echo "  {\"${bundle_dst}\": {\"name\": \"Pyzen\", \"enabled\": true}}" >&2
    exit 1
fi

cp "${textmate_xml}" "${textmate_xml}.bak"
python3 - "${textmate_xml}" "${bundle_dst}" <<'PY'
import json, re, sys
from pathlib import Path
xml_path, bundle = Path(sys.argv[1]), sys.argv[2]
text = xml_path.read_text()
match = re.search(r"<!\[CDATA\[(.*?)\]\]>", text, re.S)
data = json.loads(match.group(1)) if match else {}
data[bundle] = {"name": "Pyzen", "enabled": True}
replacement = "<![CDATA[" + json.dumps(data, ensure_ascii=False, indent=2) + "]]>"
xml_path.write_text(text[: match.start()] + replacement + text[match.end() :])
print(f"registrado {bundle} en {xml_path} (copia en {xml_path}.bak)")
PY

echo
echo "Listo. Abre PyCharm ($(basename "${config_root}")) y comprueba que los .pyzen se resaltan."
echo "Los comandos de compilación se configuran como External Tools (ver README.md)."
