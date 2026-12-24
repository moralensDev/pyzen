#!/usr/bin/env bash
# Desinstalador oficial de Pyzen.
# Elimina únicamente los artefactos propios de Pyzen dentro del prefijo indicado.
set -euo pipefail

prefix="${PYZEN_PREFIX:-${HOME}/.local}"
vscode_ext_dir="${PYZEN_VSCODE_EXT_DIR:-${HOME}/.vscode/extensions}"
dry_run=0

usage() {
    cat <<EOF
Uso: $0 [opciones]

Desinstala Pyzen del prefijo indicado sin tocar otros programas de bin/ o lib/.

Opciones:
  --prefix <dir>                 Prefijo de instalación (por defecto: ~/.local)
  --vscode-extensions-dir <dir>  Directorio de extensiones de VS Code
                                 (por defecto: ~/.vscode/extensions)
  --dry-run                      Muestra qué rutas eliminaría sin borrar nada
  -h, --help                     Muestra esta ayuda
EOF
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        --prefix)
            [[ $# -ge 2 ]] || { echo "error: --prefix requiere una ruta" >&2; exit 2; }
            prefix="$2"
            shift 2
            ;;
        --prefix=*)
            prefix="${1#*=}"
            shift
            ;;
        --vscode-extensions-dir)
            [[ $# -ge 2 ]] || { echo "error: --vscode-extensions-dir requiere una ruta" >&2; exit 2; }
            vscode_ext_dir="$2"
            shift 2
            ;;
        --vscode-extensions-dir=*)
            vscode_ext_dir="${1#*=}"
            shift
            ;;
        --dry-run)
            dry_run=1
            shift
            ;;
        -h | --help)
            usage
            exit 0
            ;;
        *)
            echo "error: opción desconocida: $1" >&2
            usage >&2
            exit 2
            ;;
    esac
done

targets=(
    "${prefix}/bin/pyzen"
    "${prefix}/lib/pyzen"
    "${prefix}/share/pyzen"
)

if [[ -d "${vscode_ext_dir}" ]]; then
    while IFS= read -r ext_path; do
        [[ -n "${ext_path}" ]] && targets+=("${ext_path}")
    done < <(find "${vscode_ext_dir}" -maxdepth 1 -mindepth 1 \
        \( -name 'moralensdev.pyzen-*' -o -name 'pyzen-*' \) | LC_ALL=C sort)
fi

if [[ "${dry_run}" -eq 1 ]]; then
    for target in "${targets[@]}"; do
        if [[ -e "${target}" || -L "${target}" ]]; then
            echo "[dry-run] eliminaría ${target}"
        fi
    done
    exit 0
fi

removed=0
for target in "${targets[@]}"; do
    if [[ -e "${target}" || -L "${target}" ]]; then
        rm -rf "${target}"
        echo "Eliminado: ${target}"
        removed=1
    fi
done

if [[ "${removed}" -eq 0 ]]; then
    echo "No se encontraron archivos de Pyzen en ${prefix}."
else
    echo "Pyzen ha sido desinstalado de ${prefix}."
fi
