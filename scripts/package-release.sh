#!/usr/bin/env bash
# Empaqueta una distribución binaria reproducible de Pyzen con verificación SHA-256.
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${repo_root}"

if [[ -d "${HOME}/.cargo/bin" ]]; then
    export PATH="${HOME}/.cargo/bin:${PATH}"
fi

out_dir="${repo_root}/dist"
skip_build=0
target_triple=""

usage() {
    cat <<EOF
Uso: $0 [opciones]

Construye y empaqueta una distribución completa de Pyzen (compilador, runtime,
biblioteca estándar, extensión de VS Code, integración de PyCharm, ejemplos,
documentación de instalación, notas de versión y manifiesto SHA-256).

Opciones:
  --out-dir <dir>    Directorio de salida (por defecto: ./dist)
  --target <triple>  Triple de destino (por defecto: host de rustc)
  --skip-build       Reutiliza target/release sin invocar cargo build --release
  -h, --help         Muestra esta ayuda
EOF
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        --out-dir)
            [[ $# -ge 2 ]] || { echo "error: --out-dir requiere una ruta" >&2; exit 2; }
            out_dir="$2"
            shift 2
            ;;
        --out-dir=*)
            out_dir="${1#*=}"
            shift
            ;;
        --target)
            [[ $# -ge 2 ]] || { echo "error: --target requiere un triple" >&2; exit 2; }
            target_triple="$2"
            shift 2
            ;;
        --target=*)
            target_triple="${1#*=}"
            shift
            ;;
        --skip-build)
            skip_build=1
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

version="$(sed -n '/^\[workspace\.package\]/,/^\[/ s/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)"
if [[ -z "${version}" ]]; then
    echo "error: no se pudo leer workspace.package.version desde Cargo.toml" >&2
    exit 1
fi

host_triple="$(rustc -vV | sed -n 's/^host: //p')"
if [[ -z "${target_triple}" ]]; then
    target_triple="${host_triple}"
fi

if [[ "${skip_build}" -eq 0 ]]; then
    if [[ "${target_triple}" == "${host_triple}" ]]; then
        cargo build --workspace --release
    else
        cargo build --workspace --release --target "${target_triple}"
    fi
fi

if [[ "${target_triple}" == "${host_triple}" && -f "target/release/pyzen" ]]; then
    release_dir="${repo_root}/target/release"
else
    release_dir="${repo_root}/target/${target_triple}/release"
fi

pyzen_bin="${release_dir}/pyzen"
runtime_lib="${release_dir}/libpyzen_runtime.a"

if [[ ! -x "${pyzen_bin}" ]]; then
    echo "error: no se encontró el binario compilado en ${pyzen_bin}" >&2
    exit 1
fi
if [[ ! -f "${runtime_lib}" ]]; then
    echo "error: no se encontró el runtime estático en ${runtime_lib}" >&2
    exit 1
fi

pkg_name="pyzen-v${version}-${target_triple}"
mkdir -p "${out_dir}"
out_dir="$(cd "${out_dir}" && pwd)"
stage_parent="$(mktemp -d)"
trap 'rm -rf "${stage_parent}"' EXIT
stage_dir="${stage_parent}/${pkg_name}"

mkdir -p \
    "${stage_dir}/bin" \
    "${stage_dir}/lib/pyzen" \
    "${stage_dir}/share/pyzen/docs" \
    "${stage_dir}/share/pyzen/examples/valid" \
    "${stage_dir}/share/pyzen/examples/projects" \
    "${stage_dir}/share/pyzen/editors/vscode-pyzen/src" \
    "${stage_dir}/share/pyzen/editors/vscode-pyzen/syntaxes" \
    "${stage_dir}/share/pyzen/editors/pycharm-pyzen"

# 1. Compilador y runtime (incluye la biblioteca estándar nativa).
cp "${pyzen_bin}" "${stage_dir}/bin/pyzen"
chmod 0755 "${stage_dir}/bin/pyzen"
cp "${runtime_lib}" "${stage_dir}/lib/pyzen/libpyzen_runtime.a"
chmod 0644 "${stage_dir}/lib/pyzen/libpyzen_runtime.a"

# 2. Extensión de VS Code (sin archivos de prueba ni artefactos temporales).
cp "${repo_root}/editors/vscode-pyzen/package.json" "${stage_dir}/share/pyzen/editors/vscode-pyzen/"
cp "${repo_root}/editors/vscode-pyzen/language-configuration.json" "${stage_dir}/share/pyzen/editors/vscode-pyzen/"
cp "${repo_root}/editors/vscode-pyzen/README.md" "${stage_dir}/share/pyzen/editors/vscode-pyzen/"
cp "${repo_root}/editors/vscode-pyzen/syntaxes/pyzen.tmLanguage.json" "${stage_dir}/share/pyzen/editors/vscode-pyzen/syntaxes/"
cp "${repo_root}/editors/vscode-pyzen/src/core.js" "${stage_dir}/share/pyzen/editors/vscode-pyzen/src/"
cp "${repo_root}/editors/vscode-pyzen/src/extension.js" "${stage_dir}/share/pyzen/editors/vscode-pyzen/src/"

# 3. Integración TextMate para PyCharm.
cp "${repo_root}/editors/pycharm-pyzen/README.md" "${stage_dir}/share/pyzen/editors/pycharm-pyzen/"
cp "${repo_root}/editors/pycharm-pyzen/install.sh" "${stage_dir}/share/pyzen/editors/pycharm-pyzen/install.sh"
chmod 0755 "${stage_dir}/share/pyzen/editors/pycharm-pyzen/install.sh"

# 4. Ejemplos verificados (archivos sueltos y proyecto multimódulo sin cachés build/).
cp "${repo_root}"/examples/valid/*.pyzen "${stage_dir}/share/pyzen/examples/valid/"
cp -R "${repo_root}/examples/projects/calculadora" "${stage_dir}/share/pyzen/examples/projects/calculadora"
rm -rf "${stage_dir}/share/pyzen/examples/projects/calculadora/build"

# 5. Manuales oficiales de usuario y referencia (Fase 18) + metadatos y scripts.
for doc_file in \
    INDEX.md \
    language-manual.md \
    language-spec.md \
    compiler-architecture.md \
    installation.md \
    projects-guide.md \
    cli.md \
    stdlib.md \
    vscode-guide.md \
    contributing-guide.md \
    compatibility.md \
    classes.md \
    modules.md \
    diagnostics.md \
    grammar.md \
    type-system.md \
    memory-model.md \
    runtime.md \
    release-notes-v${version}.md; do
    cp "${repo_root}/docs/${doc_file}" "${stage_dir}/share/pyzen/docs/${doc_file}"
done

printf '%s\n' "${version}" > "${stage_dir}/share/pyzen/VERSION"
cp "${repo_root}/LICENSE" "${stage_dir}/LICENSE"
cp "${repo_root}/LICENSE" "${stage_dir}/share/pyzen/LICENSE"
cp "${repo_root}/docs/installation.md" "${stage_dir}/INSTALL.md"
cp "${repo_root}/docs/installation.md" "${stage_dir}/share/pyzen/INSTALL.md"
cp "${repo_root}/docs/release-notes-v${version}.md" "${stage_dir}/RELEASE_NOTES.md"
cp "${repo_root}/docs/release-notes-v${version}.md" "${stage_dir}/share/pyzen/RELEASE_NOTES.md"

cp "${repo_root}/scripts/install-dist.sh" "${stage_dir}/install.sh"
cp "${repo_root}/scripts/uninstall-dist.sh" "${stage_dir}/uninstall.sh"
cp "${repo_root}/scripts/uninstall-dist.sh" "${stage_dir}/share/pyzen/uninstall.sh"
chmod 0755 "${stage_dir}/install.sh" "${stage_dir}/uninstall.sh" "${stage_dir}/share/pyzen/uninstall.sh"

# 6. Manifiesto interno de integridad SHA-256 ordenado de forma determinista.
hash_tool() {
    if command -v sha256sum >/dev/null 2>&1; then
        sha256sum "$@"
    else
        shasum -a 256 "$@"
    fi
}

(
    cd "${stage_dir}"
    while IFS= read -r rel_file; do
        hash_tool "${rel_file}"
    done < <(find . -type f ! -name 'MANIFEST.sha256' | sed 's#^\./##' | LC_ALL=C sort) > MANIFEST.sha256
)

# Verifica el manifiesto recién generado antes de comprimir.
"${stage_dir}/install.sh" --verify >/dev/null

# 7. Archivo tar.gz determinista y suma SHA-256 externa del artefacto.
archive_path="${out_dir}/${pkg_name}.tar.gz"
checksum_path="${archive_path}.sha256"
rm -f "${archive_path}" "${checksum_path}"

if tar --version 2>/dev/null | grep -q 'GNU tar'; then
    tar -C "${stage_parent}" \
        --sort=name \
        --owner=0 --group=0 --numeric-owner \
        -czf "${archive_path}" "${pkg_name}"
else
    tar -C "${stage_parent}" -czf "${archive_path}" "${pkg_name}"
fi

(
    cd "${out_dir}"
    hash_tool "${pkg_name}.tar.gz" > "${pkg_name}.tar.gz.sha256"
    if command -v sha256sum >/dev/null 2>&1; then
        sha256sum -c "${pkg_name}.tar.gz.sha256" >/dev/null
    else
        shasum -a 256 -c "${pkg_name}.tar.gz.sha256" >/dev/null
    fi
)

echo "Paquete generado:  ${archive_path}"
echo "Suma SHA-256:      ${checksum_path}"
cat "${checksum_path}"
