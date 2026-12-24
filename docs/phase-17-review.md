# Revisión de la Fase 17 — Instalación y distribución

**Estado:** completada para Linux `x86-64` (`x86_64-unknown-linux-gnu`), alcanzando el **Hito E — Producto** del roadmap.

## 1. Entregables del plan verificados

| Entregable del plan (§21) | Implementación |
| --- | --- |
| Binario del compilador | `bin/pyzen` compilado en perfil `release` (`opt-level = 3`, `lto = "thin"`, `codegen-units = 1`, `strip = "symbols"`, `overflow-checks = true`). |
| Runtime necesario | `lib/pyzen/libpyzen_runtime.a` descubierto automáticamente respecto a `current_exe()` (incluidos enlaces simbólicos) en `crates/pyzen-codegen/src/linker.rs`, sin requerir `PYZEN_RUNTIME_LIB` ni acceso al repositorio fuente. |
| Biblioteca estándar | Integrada estáticamente dentro de `libpyzen_runtime.a` (39 funciones nativas tipadas). |
| Extensión de VS Code | Incluida en `share/pyzen/editors/vscode-pyzen/` e instalable/actualizable mediante `./install.sh --install-vscode` (junto con el bundle TextMate de PyCharm en `share/pyzen/editors/pycharm-pyzen/`). |
| Documentación de instalación | `docs/installation.md`, incluida dentro del paquete como `INSTALL.md` y `share/pyzen/INSTALL.md`. |
| Ejemplos | `share/pyzen/examples/valid/*.pyzen` (30 programas) y el proyecto multimódulo completo `share/pyzen/examples/projects/calculadora/`. |
| Notas de versión | `docs/release-notes-v0.1.0.md`, incluida en el paquete como `RELEASE_NOTES.md` y `share/pyzen/RELEASE_NOTES.md`. |
| Comprobaciones de integridad | Suma externa `<paquete>.tar.gz.sha256` y manifiesto interno `MANIFEST.sha256` verificado automáticamente por `install.sh` (y `./install.sh --verify`) antes de copiar archivos. |
| Instrucciones y flujo de actualización | Sección dedicada en `docs/installation.md` y actualización atómica en `scripts/install-dist.sh` (limpieza de `lib/pyzen`, `share/pyzen` y versiones previas `moralensdev.pyzen-*` en VS Code) más desinstalador `scripts/uninstall-dist.sh`. |

## 2. Descubrimiento autónomo del runtime fuera del repositorio

Se reforzó `resolve_runtime_archive` en `crates/pyzen-codegen/src/linker.rs`:

1. Resuelve enlaces simbólicos del binario (`fs::canonicalize`) para que un
   enlace como `~/.local/bin/pyzen -> /opt/pyzen/bin/pyzen` encuentre
   `/opt/pyzen/lib/pyzen/libpyzen_runtime.a`.
2. Añade `<prefijo>/lib/pyzen/libpyzen_runtime.a` al orden de búsqueda FHS
   estándar, permitiendo instalar y desinstalar Pyzen sin mezclar ni borrar
   bibliotecas ajenas en `<prefijo>/lib/`.
3. Restringe el fallback de desarrollo (`cargo build -p pyzen-runtime`) a
   ejecutables situados dentro del árbol del repositorio y añade
   `PYZEN_DISABLE_CARGO_FALLBACK=1`, garantizando que las pruebas de
   distribución reproduzcan fielmente una máquina limpia sin Rust ni código
   fuente.

## 3. Automatización y pruebas de extremo a extremo

- **`scripts/package-release.sh`:** construye el paquete determinista
  `dist/pyzen-v0.1.0-x86_64-unknown-linux-gnu.tar.gz`, genera `MANIFEST.sha256`
  y `.tar.gz.sha256`, y verifica ambas sumas.
- **`scripts/test-dist.sh`** (ejecutado en `.github/workflows/ci.yml` y
  `.github/workflows/release.yml`):
  1. Empaqueta el `.tar.gz` y valida `.tar.gz.sha256`.
  2. Comprueba que modificar un solo byte de un archivo empaquetado hace fallar
     `./install.sh --verify`.
  3. Simula una instalación previa `0.0.9` con archivos obsoletos, una extensión
     `moralensdev.pyzen-0.0.9` y herramientas vecinas en `bin/` y `lib/`, y
     ejecuta `./install.sh --install-vscode` comprobando la actualización limpia
     a `0.1.0` sin tocar programas vecinos.
  4. Con entorno limpio (`env -i`, sin `~/.cargo/bin` en `PATH` y fuera del
     repositorio), ejecuta `pyzen --version`, `pyzen doctor`, compila y ejecuta
     `classes.pyzen`, prueba y compila el proyecto multimódulo `calculadora`, y
     crea/compila/ejecuta un proyecto nuevo con `pyzen new`.
  5. Comprueba que ocultar `libpyzen_runtime.a` falla limpiamente con `E5003`
     sin recurrir al repositorio.
  6. Ejecuta `uninstall.sh` y verifica que no quedan artefactos de Pyzen y que
     los archivos vecinos permanecen intactos.
- **`.github/workflows/release.yml`:** workflow de publicación en GitHub Actions
  para etiquetas `v*` y ejecución manual (`workflow_dispatch`).

## 4. Estado honesto de plataformas

Siguiendo la regla estricta del plan maestro (*«No declarar compatibilidad
multiplataforma hasta verificar el compilador, el runtime y el enlazado en el
sistema correspondiente»*):

- **Linux `x86-64` (`x86_64-unknown-linux-gnu`):** **verificada** de extremo a
  extremo (compilador, runtime, enlazado nativo ELF y ejecución autónoma).
- **Windows `x86-64` y macOS `ARM64`:** no se declaran compatibles en `v0.1.0`;
  quedan pendientes de runners y pruebas de enlazado nativo propios en sus
  sistemas operativos correspondientes.
