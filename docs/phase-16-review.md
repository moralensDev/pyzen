# Revisión de la Fase 16 — Integración con PyCharm

**Estado:** parcial. Integración TextMate instalada y documentada; la verificación
visual dentro de la GUI de PyCharm queda pendiente porque este entorno no permite
abrir la interfaz de forma segura.

## 1. Investigación (requisito del plan)

Sobre la instalación real: **PyCharm Community 2026.2.3**, build `262.10968.92`
(snap), plugin TextMate incluido.

Hallazgos:

- El plugin TextMate de IntelliJ consume bundles con el **formato de una
  extensión de VS Code**: `package.json` con `contributes.languages` y
  `contributes.grammars`, más `syntaxes/*.tmLanguage.json`. Se comprobó con los
  bundles que el propio IDE trae (`go`, `bazel`, ...).
- El lector de plists es `JsonOrXmlOrYamlPlistReader`: acepta JSON, XML y YAML.
- Los bundles de usuario se guardan en `options/textmate.xml` como JSON dentro
  de CDATA: mapa `ruta → {name, enabled}`.
- La asociación de `.pyzen` sale de `contributes.languages[].extensions`.
- No hay LSP en PyCharm Community para este caso; no se promete.

## 2. Entregado

- `editors/pycharm-pyzen/install.sh`: copia el bundle a
  `~/.local/share/pyzen/textmate/Pyzen` y autodetecta el directorio más
  reciente `~/.config/JetBrains/PyCharm*` (o `PyCharmCE*`), registrándolo en
  `options/textmate.xml` con copia `.bak`. Soporta `--dry-run`, `--no-register`,
  `--uninstall` y `PYCHARM_CONFIG`.
- Bundle instalado en esta máquina para PyCharm 2026.2 (no para 2026.1).
- `editors/pycharm-pyzen/README.md`: instalación, External Tools
  (`check`/`build`/`run`) y limitaciones.
- `editors/pycharm-pyzen/test/install_test.sh`: prueba completa del instalador
  (dry-run, instalación, idempotencia, desinstalación y autodetección de la
  versión más reciente de PyCharm) sobre un directorio temporal, ejecutada
  tanto localmente como en GitHub Actions CI.

## 3. Verificación automática

- `editors/pycharm-pyzen/test/install_test.sh` en verde.
- La gramática y el `package.json` son los mismos que valida la extensión de
  VS Code (`node --test test/core.test.js test/package.test.js test/integration.test.js`).
- `textmate.xml` resultante es JSON válido con una sola entrada:
  `{"/home/alens-james/.local/share/pyzen/textmate/Pyzen": {"name": "Pyzen", "enabled": true}}`.
- `fmt`, `clippy -D warnings`, build y suite completa del compilador en verde.

## 4. Verificación manual pendiente

Abrir PyCharm 2026.2 y comprobar:

1. Un archivo `.pyzen` se abre con resaltado.
2. `Settings > Editor > TextMate Bundles` muestra «Pyzen» habilitado.
3. Configurar las External Tools y ejecutar `pyzen check`/`build`/`run`.
4. Los errores de la consola son navegables (`archivo:línea:columna`).

Si algo falla, `install.sh --uninstall` revierte la configuración y el bundle.

## 5. Limitaciones

- Sin LSP: no hay diagnósticos en tiempo de edición, autocompletado ni ir a
  definición.
- Sin integración en la vista Problems (solo consola de ejecución).
- La verificación visual no se pudo hacer en este entorno.
