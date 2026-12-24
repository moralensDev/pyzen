#!/usr/bin/env bash
# Prueba extremo a extremo de empaquetado, verificación SHA-256, instalación,
# actualización, compilación/ejecución aislada fuera del repositorio y desinstalación.
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
if [[ -d "${HOME}/.cargo/bin" ]]; then
    export PATH="${HOME}/.cargo/bin:${PATH}"
fi

sandbox="$(mktemp -d)"
trap 'rm -rf "${sandbox}"' EXIT

dist_dir="${sandbox}/dist"
extract_dir="${sandbox}/extract"
tamper_dir="${sandbox}/tamper"
prefix_dir="${sandbox}/prefix"
vscode_dir="${sandbox}/vscode-ext"
work_dir="${sandbox}/workspace"
fake_home="${sandbox}/home"

mkdir -p "${dist_dir}" "${extract_dir}" "${tamper_dir}" "${prefix_dir}" "${vscode_dir}" "${work_dir}" "${fake_home}"

# 1. Empaquetar distribución release.
skip_flag=()
if [[ -x "${repo_root}/target/release/pyzen" && -f "${repo_root}/target/release/libpyzen_runtime.a" ]]; then
    skip_flag=(--skip-build)
fi
"${repo_root}/scripts/package-release.sh" --out-dir "${dist_dir}" "${skip_flag[@]}" >/dev/null

archive="$(find "${dist_dir}" -maxdepth 1 -name 'pyzen-v*.tar.gz' | head -n 1)"
checksum="${archive}.sha256"
[[ -f "${archive}" ]]
[[ -f "${checksum}" ]]

# 2. Verificar checksum externo del tarball.
(
    cd "${dist_dir}"
    if command -v sha256sum >/dev/null 2>&1; then
        sha256sum -c "$(basename "${checksum}")" >/dev/null
    else
        shasum -a 256 -c "$(basename "${checksum}")" >/dev/null
    fi
)

# 3. Extraer y comprobar detección de corrupción (integridad SHA-256 interna).
tar -C "${tamper_dir}" -xzf "${archive}"
tamper_pkg="$(find "${tamper_dir}" -mindepth 1 -maxdepth 1 -type d | head -n 1)"
"${tamper_pkg}/install.sh" --verify >/dev/null
printf '\n# corrupto\n' >> "${tamper_pkg}/INSTALL.md"
if "${tamper_pkg}/install.sh" --verify >/dev/null 2>&1; then
    echo "error: install.sh --verify no detectó un archivo modificado" >&2
    exit 1
fi

# 4. Simular una instalación previa (v0.0.9) y archivos vecinos ajenos a Pyzen
#    para probar tanto la actualización limpia como el respeto a otros programas.
mkdir -p \
    "${prefix_dir}/bin" \
    "${prefix_dir}/lib/pyzen" \
    "${prefix_dir}/share/pyzen" \
    "${vscode_dir}/moralensdev.pyzen-0.0.9"
printf '#!/usr/bin/env bash\necho vecino\n' > "${prefix_dir}/bin/herramienta-vecina"
chmod 0755 "${prefix_dir}/bin/herramienta-vecina"
printf '!<arch>\n' > "${prefix_dir}/lib/libvecina.a"
printf '0.0.9\n' > "${prefix_dir}/share/pyzen/VERSION"
printf 'obsoleto\n' > "${prefix_dir}/share/pyzen/obsoleto.txt"
printf '{}' > "${vscode_dir}/moralensdev.pyzen-0.0.9/package.json"

# 5. Extraer paquete intacto, probar --dry-run e instalar/actualizar.
tar -C "${extract_dir}" -xzf "${archive}"
pkg_dir="$(find "${extract_dir}" -mindepth 1 -maxdepth 1 -type d | head -n 1)"

"${pkg_dir}/install.sh" \
    --prefix "${prefix_dir}" \
    --install-vscode \
    --vscode-extensions-dir "${vscode_dir}" \
    --dry-run >/dev/null
# El dry-run no debe haber borrado aún la versión previa.
[[ -f "${prefix_dir}/share/pyzen/obsoleto.txt" ]]

"${pkg_dir}/install.sh" \
    --prefix "${prefix_dir}" \
    --install-vscode \
    --vscode-extensions-dir "${vscode_dir}" >/dev/null

# Comprobar actualización limpia y preservación de vecinos.
[[ "$(tr -d '[:space:]' < "${prefix_dir}/share/pyzen/VERSION")" == "0.1.0" ]]
[[ ! -e "${prefix_dir}/share/pyzen/obsoleto.txt" ]]
[[ -f "${prefix_dir}/share/pyzen/docs/INDEX.md" ]]
[[ -f "${prefix_dir}/share/pyzen/docs/language-manual.md" ]]
[[ -f "${prefix_dir}/share/pyzen/docs/projects-guide.md" ]]
[[ -f "${prefix_dir}/share/pyzen/docs/vscode-guide.md" ]]
[[ -f "${prefix_dir}/share/pyzen/docs/contributing-guide.md" ]]
[[ ! -d "${vscode_dir}/moralensdev.pyzen-0.0.9" ]]
[[ -f "${vscode_dir}/moralensdev.pyzen-0.1.0/package.json" ]]
[[ -x "${prefix_dir}/bin/herramienta-vecina" ]]
[[ -f "${prefix_dir}/lib/libvecina.a" ]]

# 6. Ejecutar el compilador instalado desde fuera del repositorio con PATH limpio
#    (sin ~/.cargo/bin y con PYZEN_DISABLE_CARGO_FALLBACK=1).
clean_env=(
    env -i
    HOME="${fake_home}"
    PATH="${prefix_dir}/bin:/usr/local/bin:/usr/bin:/bin"
    PYZEN_DISABLE_CARGO_FALLBACK=1
)

ver_out="$("${clean_env[@]}" pyzen --version)"
[[ "${ver_out}" == "pyzen 0.1.0" ]]

(
    cd "${work_dir}"
    "${clean_env[@]}" pyzen doctor >/dev/null

    # Compilar y ejecutar un ejemplo instalado con clases.
    "${clean_env[@]}" pyzen build "${prefix_dir}/share/pyzen/examples/valid/classes.pyzen" -o "${work_dir}/classes_bin" >/dev/null
    "${clean_env[@]}" "${work_dir}/classes_bin" >/dev/null

    # Copiar y probar el proyecto multimódulo empaquetado.
    cp -R "${prefix_dir}/share/pyzen/examples/projects/calculadora" "${work_dir}/calculadora"
    (
        cd "${work_dir}/calculadora"
        "${clean_env[@]}" pyzen test >/dev/null
        "${clean_env[@]}" pyzen build >/dev/null
        "${clean_env[@]}" ./build/calculadora >/dev/null
    )

    # Crear, probar, compilar y ejecutar un proyecto nuevo desde cero.
    "${clean_env[@]}" pyzen new app_limpia >/dev/null
    (
        cd "${work_dir}/app_limpia"
        "${clean_env[@]}" pyzen check >/dev/null
        "${clean_env[@]}" pyzen test >/dev/null
        "${clean_env[@]}" pyzen build >/dev/null
        [[ "$("${clean_env[@]}" ./build/app_limpia)" == "Hola desde app_limpia!" ]]
    )
)

# 7. Verificar que, si falta libpyzen_runtime.a en la instalación, falla con E5003
#    en lugar de depender silenciosamente del repositorio de desarrollo.
mv "${prefix_dir}/lib/pyzen/libpyzen_runtime.a" "${prefix_dir}/lib/pyzen/libpyzen_runtime.a.hidden"
if (cd "${work_dir}/app_limpia" && "${clean_env[@]}" pyzen clean >/dev/null && "${clean_env[@]}" pyzen build >/dev/null 2>&1); then
    echo "error: pyzen build tuvo éxito sin libpyzen_runtime.a instalada" >&2
    exit 1
fi
mv "${prefix_dir}/lib/pyzen/libpyzen_runtime.a.hidden" "${prefix_dir}/lib/pyzen/libpyzen_runtime.a"

# 8. Desinstalación limpia preservando archivos vecinos.
"${prefix_dir}/share/pyzen/uninstall.sh" \
    --prefix "${prefix_dir}" \
    --vscode-extensions-dir "${vscode_dir}" >/dev/null

[[ ! -e "${prefix_dir}/bin/pyzen" ]]
[[ ! -d "${prefix_dir}/lib/pyzen" ]]
[[ ! -d "${prefix_dir}/share/pyzen" ]]
[[ ! -d "${vscode_dir}/moralensdev.pyzen-0.1.0" ]]
[[ -x "${prefix_dir}/bin/herramienta-vecina" ]]
[[ -f "${prefix_dir}/lib/libvecina.a" ]]

echo "distribución e instalación limpia: ok"
