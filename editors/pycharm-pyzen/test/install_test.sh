#!/usr/bin/env bash
# Prueba del instalador sobre un directorio de configuración temporal.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
installer="${here}/../install.sh"

if ! command -v python3 >/dev/null 2>&1; then
    echo "python3 no disponible: prueba omitida"
    exit 0
fi

tmp="$(mktemp -d)"
trap 'rm -rf "${tmp}"' EXIT
mkdir -p "${tmp}/config/options" "${tmp}/data"
cat > "${tmp}/config/options/textmate.xml" <<'XML'
<application>
  <component name="TextMateUserBundlesSettings"><![CDATA[{}]]></component>
</application>
XML

run_installer() {
    PYZEN_SKIP_IDE_CHECK=1 PYCHARM_CONFIG="${tmp}/config" XDG_DATA_HOME="${tmp}/data" \
        "${installer}" "$@"
}

# 1. Dry-run: no modifica nada.
run_installer --dry-run >/dev/null
[[ ! -d "${tmp}/data/pyzen" ]]
grep -q 'CDATA\[{}\]' "${tmp}/config/options/textmate.xml"

# 2. Instalación real en el sandbox.
run_installer >/dev/null
[[ -f "${tmp}/data/pyzen/textmate/Pyzen/package.json" ]]
[[ -f "${tmp}/data/pyzen/textmate/Pyzen/syntaxes/pyzen.tmLanguage.json" ]]
grep -q 'Pyzen' "${tmp}/config/options/textmate.xml"
grep -q '"enabled": true' "${tmp}/config/options/textmate.xml"
[[ -f "${tmp}/config/options/textmate.xml.bak" ]]

# 3. Idempotencia: una segunda instalación no duplica ni corrompe el XML.
run_installer >/dev/null
python3 - "${tmp}/config/options/textmate.xml" <<'PY'
import json, re, sys
text = open(sys.argv[1]).read()
data = json.loads(re.search(r"<!\[CDATA\[(.*?)\]\]>", text, re.S).group(1))
assert len(data) == 1, data
assert next(iter(data.values())) == {"name": "Pyzen", "enabled": True}
PY

# 4. Desinstalación: elimina bundle y entrada, conservando un JSON válido.
run_installer --uninstall >/dev/null
[[ ! -d "${tmp}/data/pyzen/textmate/Pyzen" ]]
python3 - "${tmp}/config/options/textmate.xml" <<'PY'
import json, re, sys
text = open(sys.argv[1]).read()
data = json.loads(re.search(r"<!\[CDATA\[(.*?)\]\]>", text, re.S).group(1))
assert data == {}, data
PY

# 5. Autodetección de versión más reciente cuando PYCHARM_CONFIG no está definido.
mkdir -p "${tmp}/xdg_cfg/JetBrains/PyCharmCE2025.3/options" \
         "${tmp}/xdg_cfg/JetBrains/PyCharm2026.3/options"
for dir in PyCharmCE2025.3 PyCharm2026.3; do
    cat > "${tmp}/xdg_cfg/JetBrains/${dir}/options/textmate.xml" <<'XML'
<application>
  <component name="TextMateUserBundlesSettings"><![CDATA[{}]]></component>
</application>
XML
done

PYZEN_SKIP_IDE_CHECK=1 XDG_CONFIG_HOME="${tmp}/xdg_cfg" XDG_DATA_HOME="${tmp}/data" \
    "${installer}" >/dev/null
grep -q '"Pyzen"' "${tmp}/xdg_cfg/JetBrains/PyCharm2026.3/options/textmate.xml"
grep -q 'CDATA\[{}\]' "${tmp}/xdg_cfg/JetBrains/PyCharmCE2025.3/options/textmate.xml"

echo "instalador de PyCharm: ok"
