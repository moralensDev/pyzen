# Soporte de editores

**Estado:** extensión de VS Code implementada en `editors/vscode-pyzen/`
(Fase 15) e integración de PyCharm mediante bundle TextMate en
`editors/pycharm-pyzen/` (Fase 16, verificación visual pendiente); LSP
pendiente.  
**Prioridad:** VS Code antes que PyCharm.

## 1. Objetivo

Permitir que los usuarios desarrollen Pyzen desde un editor con:

- Resaltado de sintaxis.
- Reconocimiento de archivos `.pyzen`.
- Diagnósticos del compilador.
- Comandos para compilar y ejecutar.
- Navegación a definiciones.
- Información de tipos.
- Formateo básico.

## 2. Arquitectura

```text
Editor (VS Code / PyCharm)
        │
        ▼
Extensión del editor
        │  interfaz estable
        ▼
CLI `pyzen`  ──────────►  compilador
        │
        ▼
Diagnósticos estructurados (texto o JSON)
```

La extensión no ejecuta Python. Se comunica con `pyzen` mediante una interfaz
estable. Cuando exista un servidor de lenguaje, la extensión podrá usar LSP.

## 3. VS Code

### 3.1. Primera versión (implementada)

- [x] Extensión independiente en `editors/vscode-pyzen/`.
- [x] Gramática TextMate para `.pyzen`.
- [x] Comandos `Pyzen: Build`, `Pyzen: Run`, `Pyzen: Check` y
  `Pyzen: Test Project`.
- [x] Configuración de la ruta del compilador (`pyzen.compilerPath`).
- [x] Salida del compilador en un canal dedicado (`Pyzen`).
- [x] Diagnósticos con ubicación (JSON del compilador, código, ayuda,
  etiquetas secundarias como información relacionada y enrutamiento al archivo
  real en proyectos multimódulo).

### 3.2. Segunda versión

- Language Server Protocol.
- Diagnósticos en tiempo de edición.
- [x] Ir a definición (versión básica: documento actual).
- [x] Información al pasar el ratón (biblioteca incorporada, palabras clave y
  tipos).
- Autocompletado básico.
- [x] Formateo básico (espacios finales y salto de línea final).

### 3.3. Criterios de aceptación

- [x] La extensión reconoce archivos `.pyzen`.
- [x] El usuario puede compilar desde el editor (comando en terminal).
- [x] Los errores de tipos aparecen en la ubicación correcta (columnas
  1-based del compilador convertidas a rangos 0-based de VS Code).
- [x] La instalación está documentada (`editors/vscode-pyzen/README.md`).
- [x] La extensión no necesita Python.

## 4. PyCharm

### 4.1. Investigación previa

Investigación realizada (Fase 16) sobre **PyCharm Community 2026.2.3**
(build `262.10968.92`, snap):

- Mecanismo elegido: el plugin **TextMate** incluido en el IDE. Consume
  bundles con el mismo formato que una extensión de VS Code (`package.json`
  con `contributes.languages/grammars` y `syntaxes/*.tmLanguage.json`), como
  demuestran los bundles propios del IDE (`go`, `bazel`, ...). Su lector
  `JsonOrXmlOrYamlPlistReader` acepta JSON.
- Tipos de archivo: se registran desde `contributes.languages[].extensions`
  (`.pyzen`).
- Configuración de bundles: `options/textmate.xml`
  (`TextMateUserBundlesSettings`, mapa ruta → `{name, enabled}`).
- Ejecución de herramientas externas: `Settings > Tools > External Tools`.
- Diagnósticos: la salida `archivo:línea:columna` de `pyzen` es navegable en la
  consola de ejecución.
- No hay LSP en PyCharm Community para este caso, así que no se promete.

### 4.2. Primera versión (implementada, pendiente de verificación visual)

- [x] Reconocimiento de `.pyzen` (bundle TextMate).
- [x] Resaltado de sintaxis.
- [x] Ejecución de `pyzen check`, `pyzen build` y `pyzen run` (External Tools).
- [x] Diagnósticos navegables en consola.
- [x] Configuración de la ruta del compilador (PATH o ruta absoluta en la
  External Tool).
- Instalador `editors/pycharm-pyzen/install.sh` con copia de seguridad de la
  configuración y desinstalación.

### 4.3. Criterios de aceptación

- [x] La versión objetivo está identificada (PyCharm Community 2026.2.3).
- [x] La instalación está documentada (`editors/pycharm-pyzen/README.md`).
- [ ] Verificación visual dentro de la GUI de PyCharm (no posible en este
  entorno sin interfaz; pendiente de que el usuario la abra).
- No se promete una integración completa sin pruebas: no hay LSP,
  autocompletado ni integración con la vista Problems.

## 5. Interfaz con el compilador

### 5.1. Comandos previstos

```bash
pyzen check archivo.pyzen
pyzen build archivo.pyzen
pyzen run archivo.pyzen
pyzen --version
```

### 5.2. Diagnósticos

El compilador ofrece salida de texto (`--format text`) y un arreglo JSON
estructurado conforme a RFC 8259 (`--format json`) con posiciones 1-based:

```json
[
  {
    "file": "src/main.pyzen",
    "code": "E0301",
    "severity": "error",
    "message": "tipo incompatible en la asignación",
    "labels": [
      {
        "style": "primary",
        "message": "se esperaba `int`, se encontró `str`",
        "byte_start": 12,
        "byte_end": 20,
        "start_line": 3,
        "start_column": 13,
        "end_line": 3,
        "end_column": 21
      }
    ],
    "notes": [],
    "help": "proporciona un valor entero o cambia el tipo declarado"
  }
]
```

### 5.3. Códigos de salida

| Código | Significado |
| --- | --- |
| `0` | Éxito |
| `1` | Error de compilación o ejecución |
| `2` | Error de uso |

## 6. Resaltado de sintaxis

Categorías iniciales:

- Palabras clave.
- Nombres de tipos.
- Números.
- Cadenas.
- Comentarios.
- Operadores.
- Funciones.
- Variables.
- Errores.

La gramática de resaltado debe coincidir con `docs/grammar.md`. No debe
resaltar construcciones no admitidas como si fueran válidas.

## 7. Limitaciones actuales

- La extensión de VS Code existe, pero no se ha probado manualmente dentro de
  una ventana de VS Code en este entorno sin interfaz gráfica; se verifican sus
  metadatos, gramática, lógica y contrato con el compilador mediante
  `node --test`.
- No existe LSP: los diagnósticos se piden al abrir/guardar.
- Ir a definición solo busca en el documento actual.
- No hay autocompletado.
- En PyCharm la integración usa el plugin TextMate y External Tools (sin LSP ni
  integración con la vista Problems), y queda pendiente la comprobación visual
  en un entorno con interfaz gráfica.

Este documento describe el plan y el estado real de cada parte.
