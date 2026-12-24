# Pyzen para VS Code

Extensión oficial de Pyzen para Visual Studio Code. No depende de Python ni de
Node en tiempo de ejecución: solo invoca el compilador `pyzen`.

## Funcionalidades

- Reconocimiento de archivos `.pyzen` y resaltado de sintaxis TextMate
  (comentarios, cadenas con escapes, números en todas las bases, palabras clave,
  tipos, funciones de la biblioteca estándar, `self`, clases y funciones).
- Diagnósticos del compilador al abrir y guardar (incluidos errores en módulos
  importados de un proyecto multimódulo, asignados a su archivo real), con
  ubicación exacta, código (`E0301`, `E2013`, ...), ayuda y etiquetas
  secundarias como información relacionada.
- Comandos:
  - `Pyzen: Check` — comprueba el archivo actual y publica diagnósticos.
  - `Pyzen: Build` — compila el archivo actual en una terminal.
  - `Pyzen: Run` — ejecuta el archivo actual en una terminal.
  - `Pyzen: Test Project` — ejecuta `pyzen test` en la raíz del proyecto.
- Ir a definición (archivo actual) para clases, funciones, campos y variables.
- Hover con ayuda de funciones incorporadas, palabras clave y tipos.
- Esquema de símbolos (outline) del documento.
- Formateo básico conservador: elimina espacios finales y normaliza el salto de
  línea final; nunca reindenta código.
- Configuración de la ruta del compilador y de cuándo comprobar.

## Requisitos

- VS Code 1.85 o superior.
- El compilador `pyzen` accesible en `PATH` o configurado en
  `pyzen.compilerPath`.

## Instalación

### Desarrollo (F5)

1. Abre la carpeta `editors/vscode-pyzen` en VS Code.
2. Pulsa `F5` para lanzar una ventana de extensión.

### Instalación manual

Copia la carpeta a tu directorio de extensiones de VS Code:

```bash
ln -s "$PWD/editors/vscode-pyzen" ~/.vscode/extensions/pyzen-0.1.0
```

Reinicia VS Code.

## Configuración

| Ajuste | Por defecto | Descripción |
| --- | --- | --- |
| `pyzen.compilerPath` | `pyzen` | Ruta al ejecutable del compilador. |
| `pyzen.diagnostics.enabled` | `true` | Activa los diagnósticos. |
| `pyzen.diagnostics.onOpen` | `true` | Comprueba al abrir. |
| `pyzen.diagnostics.onSave` | `true` | Comprueba al guardar. |

## Limitaciones

- No hay Language Server Protocol todavía: los diagnósticos se piden al
  compilador al abrir/guardar, no en tiempo de edición.
- Ir a definición solo busca en el documento actual.
- El formateo es deliberadamente mínimo (no hay formateador oficial aún).
- Sin autocompletado.

## Pruebas

```bash
cd editors/vscode-pyzen
node --test test/core.test.js test/package.test.js test/integration.test.js
```

Las pruebas cubren la lógica pura de la extensión, los metadatos de VS Code, la
gramática y el contrato JSON real con el binario `pyzen` (se omite si no está
compilado).
