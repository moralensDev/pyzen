#!/usr/bin/env bash
# Instalador y actualizador oficial de paquetes binarios de Pyzen.
set -euo pipefail

bundle_root="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
prefix="${PYZEN_PREFIX:-${HOME}/.local}"
vscode_ext_dir="${PYZEN_VSCODE_EXT_DIR:-${HOME}/.vscode/extensions}"
install_vscode=0
verify_only=0
run_doctor=1
dry_run=0

usage() {
    cat <<EOF
Uso: $0 [opciones]

Instala o actualiza una distribución de Pyzen tras verificar su integridad SHA-256.

Opciones:
  --prefix <dir>                 Prefijo de instalación (por defecto: ~/.local)
  --install-vscode               Instala/actualiza la extensión de VS Code
  --vscode-extensions-dir <dir>  Directorio de extensiones de VS Code
                                 (por defecto: ~/.vscode/extensions)
  --verify                       Solo verifica las sumas SHA-256 del paquete y termina
  --no-doctor                    Omite la verificación final 'pyzen doctor'
  --dry-run                      Muestra las acciones sin modificar el sistema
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
        --install-vscode)
            install_vscode=1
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
        --verify)
            verify_only=1
            shift
            ;;
        --no-doctor)
            run_doctor=0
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

verify_manifest() {
    local manifest="${bundle_root}/MANIFEST.sha256"
    if [[ ! -f "${manifest}" ]]; then
        echo "error: no se encontró ${manifest} en el paquete" >&2
        exit 1
    fi
    echo "Verificando integridad SHA-256 de los artefactos..."
    if command -v sha256sum >/dev/null 2>&1; then
        (cd "${bundle_root}" && sha256sum -c MANIFEST.sha256 >/dev/null)
    elif command -v shasum >/dev/null 2>&1; then
        (cd "${bundle_root}" && shasum -a 256 -c MANIFEST.sha256 >/dev/null)
    else
        echo "error: no se encontró 'sha256sum' ni 'shasum' para verificar la integridad" >&2
        exit 1
    fi
    echo "Integridad SHA-256 verificada correctamente."
}

verify_manifest

if [[ "${verify_only}" -eq 1 ]]; then
    exit 0
fi

version="0.1.0"
if [[ -f "${bundle_root}/share/pyzen/VERSION" ]]; then
    version="$(tr -d '[:space:]' < "${bundle_root}/share/pyzen/VERSION")"
fi

bin_dst="${prefix}/bin"
lib_dst="${prefix}/lib/pyzen"
share_dst="${prefix}/share/pyzen"
old_version=""
if [[ -f "${share_dst}/VERSION" ]]; then
    old_version="$(tr -d '[:space:]' < "${share_dst}/VERSION")"
elif [[ -x "${bin_dst}/pyzen" ]]; then
    old_version="$("${bin_dst}/pyzen" --version 2>/dev/null | awk '{print $2}' || echo "anterior")"
fi

if [[ "${dry_run}" -eq 1 ]]; then
    if [[ -n "${old_version}" ]]; then
        echo "[dry-run] Actualizaría Pyzen (${old_version} -> ${version}) en ${prefix}"
    else
        echo "[dry-run] Instalaría Pyzen ${version} en ${prefix}"
    fi
    echo "[dry-run]   binario:  ${bin_dst}/pyzen"
    echo "[dry-run]   runtime:  ${lib_dst}/libpyzen_runtime.a"
    echo "[dry-run]   recursos: ${share_dst}/"
    if [[ "${install_vscode}" -eq 1 ]]; then
        echo "[dry-run]   VS Code:  ${vscode_ext_dir}/moralensdev.pyzen-${version}/"
    fi
    exit 0
fi

if [[ -n "${old_version}" ]]; then
    echo "Actualizando Pyzen (${old_version} -> ${version}) en ${prefix}..."
else
    echo "Instalando Pyzen ${version} en ${prefix}..."
fi

mkdir -p "${bin_dst}" "${prefix}/lib" "${prefix}/share"

# Limpia directorios exclusivos de Pyzen antes de copiar para que una
# actualización nunca deje archivos obsoletos de una versión anterior.
rm -rf "${lib_dst}" "${share_dst}"
mkdir -p "${lib_dst}" "${share_dst}"

cp "${bundle_root}/bin/pyzen" "${bin_dst}/pyzen.tmp.$$"
chmod 0755 "${bin_dst}/pyzen.tmp.$$"
mv -f "${bin_dst}/pyzen.tmp.$$" "${bin_dst}/pyzen"

cp "${bundle_root}/lib/pyzen/libpyzen_runtime.a" "${lib_dst}/libpyzen_runtime.a"
chmod 0644 "${lib_dst}/libpyzen_runtime.a"

cp -R "${bundle_root}/share/pyzen/." "${share_dst}/"
chmod 0755 "${share_dst}/uninstall.sh"
if [[ -f "${share_dst}/editors/pycharm-pyzen/install.sh" ]]; then
    chmod 0755 "${share_dst}/editors/pycharm-pyzen/install.sh"
fi

if [[ "${install_vscode}" -eq 1 ]]; then
    mkdir -p "${vscode_ext_dir}"
    # Elimina versiones previas de la extensión para evitar duplicados en VS Code.
    find "${vscode_ext_dir}" -maxdepth 1 -mindepth 1 \
        \( -name 'moralensdev.pyzen-*' -o -name 'pyzen-*' \) \
        -exec rm -rf {} +
    target_ext="${vscode_ext_dir}/moralensdev.pyzen-${version}"
    mkdir -p "${target_ext}"
    cp -R "${bundle_root}/share/pyzen/editors/vscode-pyzen/." "${target_ext}/"
    echo "Extensión de VS Code instalada en: ${target_ext}"
fi

echo "Versión instalada: $("${bin_dst}/pyzen" --version)"

if [[ "${run_doctor}" -eq 1 ]]; then
    echo
    "${bin_dst}/pyzen" doctor
fi

case ":${PATH}:" in
    *":${bin_dst}:"*) ;;
    *)
        echo
        echo "Nota: añade '${bin_dst}' a tu PATH para invocar 'pyzen' desde cualquier carpeta:"
        echo "  export PATH=\"${bin_dst}:\$PATH\""
        ;;
esac

echo
echo "Instalación completada. Para desinstalar en cualquier momento:"
echo "  ${share_dst}/uninstall.sh --prefix \"${prefix}\""
