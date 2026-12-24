# Pyzen para PyCharm

Integración de Pyzen con PyCharm mediante el plugin **TextMate** que ya incluye
el IDE. No requiere Python ni Node en tiempo de ejecución: solo el compilador
`pyzen`.

## Versión objetivo identificada

Investigado sobre la instalación real de esta máquina:

- **PyCharm Community 2026.2.3** (build `262.10968.92`, snap).
- Plugin `textmate` incluido (`org.jetbrains.plugins.textmate`).
- Configuración: `~/.config/JetBrains/PyCharm2026.2/`.
- El plugin TextMate consume bundles con el **mismo formato que una extensión de
  VS Code**: `package.json` con `contributes.languages` / `contributes.grammars`
  y `syntaxes/*.tmLanguage.json` (lo confirmé con los bundles que trae el propio
  IDE, como `go` o `bazel`, y con su lector `JsonOrXmlOrYamlPlistReader`).

Por eso reutilizamos la gramática de `editors/vscode-pyzen`: una sola fuente de
verdad para ambas integraciones.

## Instalación

```bash
editors/pycharm-pyzen/install.sh
```

El script:

1. Copia el bundle a `~/.local/share/pyzen/textmate/Pyzen`.
2. Si PyCharm **no** está en ejecución, autodetecta la versión más reciente en
   `~/.config/JetBrains/PyCharm*` (o `PyCharmCE*`) y registra el bundle en
   `<config>/options/textmate.xml` (haciendo antes una copia `.bak`).
3. Si PyCharm está abierto, no toca la configuración: ciérralo y repite el
   comando.

Opciones:

```bash
install.sh --dry-run      # muestra lo que haría sin tocar nada
install.sh --no-register  # solo copia el bundle
install.sh --uninstall    # lo elimina
PYCHARM_CONFIG=... install.sh  # otra instalación/versión
```

Alternativa manual: `Settings > Editor > TextMate Bundles > +` y selecciona la
carpeta `~/.local/share/pyzen/textmate/Pyzen`.

Reinicia PyCharm. Los archivos `.pyzen` deben abrirse con resaltado y los
comentarios `#`, corchetes e indentación funcionando.

## Comandos de compilación (External Tools)

`Settings > Tools > External Tools` y crea tres herramientas con el ejecutable
`pyzen` (en `PATH` o ruta absoluta):

| Nombre | Programa | Argumentos | Directorio de trabajo |
| --- | --- | --- | --- |
| Pyzen Check | `pyzen` | `check --format text $FilePath$` | `$FileDir$` |
| Pyzen Build | `pyzen` | `build $FilePath$` | `$FileDir$` |
| Pyzen Run | `pyzen` | `run $FilePath$` | `$FileDir$` |

La salida del compilador incluye `archivo.pyzen:línea:columna`, que PyCharm
muestra como enlaces navegables en la consola de ejecución.

Para comprobar el proyecto entero, usa `pyzen check` con el directorio del
proyecto como working directory.

## Qué funciona y qué no

- [x] Reconocimiento de archivos `.pyzen`.
- [x] Resaltado de sintaxis TextMate (misma gramática que VS Code).
- [x] Comentarios, corchetes e indentación.
- [x] Ejecución de `pyzen check/build/run` desde External Tools.
- [x] Diagnósticos navegables en la consola de ejecución.
- [ ] Language Server Protocol (no existe aún servidor LSP).
- [ ] Autocompletado, ir a definición o inspecciones en tiempo de edición.
- [ ] Integración en la vista Problems.

## Verificación

Lo verificado de forma automática: estructura y JSON del bundle, gramática y
compatibilidad de formato con los bundles que trae el propio PyCharm, y fusión
segura de `textmate.xml` (con copia de seguridad). No se ha podido abrir la
interfaz gráfica de PyCharm en este entorno, así que el resaltado y los External
Tools requieren una comprobación visual tuya tras reiniciar el IDE.
