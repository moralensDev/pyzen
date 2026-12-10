# Soporte de editores

**Estado:** planificado; no implementado.  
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

### 3.1. Primera versión

- Extensión independiente en `editors/vscode-pyzen/`.
- Gramática TextMate para `.pyzen`.
- Comando `Pyzen: Build`.
- Comando `Pyzen: Run`.
- Comando `Pyzen: Check`.
- Configuración de la ruta del compilador.
- Salida del compilador en un canal dedicado.
- Diagnósticos con ubicación.

### 3.2. Segunda versión

- Language Server Protocol.
- Diagnósticos en tiempo de edición.
- Ir a definición.
- Información al pasar el ratón.
- Autocompletado básico.
- Formateo.

### 3.3. Criterios de aceptación

- La extensión reconoce archivos `.pyzen`.
- El usuario puede compilar desde el editor.
- Los errores de tipos aparecen en la ubicación correcta.
- La instalación está documentada.
- La extensión no necesita Python.

## 4. PyCharm

### 4.1. Investigación previa

Antes de prometer soporte hay que investigar:

- Mecanismos de extensión de la versión objetivo de PyCharm.
- Soporte de tipos de archivo personalizados.
- Integración de resaltado.
- Ejecución de herramientas externas.
- Diagnósticos y navegación.
- Requisitos de plugins y compatibilidad de versiones.

### 4.2. Primera versión

- Reconocimiento de `.pyzen`.
- Resaltado de sintaxis.
- Ejecución de `pyzen build` y `pyzen run`.
- Diagnósticos.
- Configuración de la ruta del compilador.

### 4.3. Criterios de aceptación

- La integración funciona en una versión identificada de PyCharm.
- La instalación está documentada.
- No se promete una integración completa sin pruebas.

## 5. Interfaz con el compilador

### 5.1. Comandos previstos

```bash
pyzen check archivo.pyzen
pyzen build archivo.pyzen
pyzen run archivo.pyzen
pyzen --version
```

### 5.2. Diagnósticos

En una primera fase, el editor puede analizar la salida de texto. En una fase
posterior se ofrecerá JSON:

```json
{
  "code": "E0301",
  "severity": "error",
  "message": "tipo incompatible en la asignación",
  "file": "main.pyzen",
  "range": {
    "start": { "line": 3, "column": 12 },
    "end": { "line": 3, "column": 20 }
  },
  "labels": [],
  "help": "proporciona un valor entero o cambia el tipo declarado"
}
```

La estructura exacta se definirá antes de considerarla estable.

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

- No existe CLI `pyzen`.
- No existe salida JSON.
- No existe LSP.
- No existe extensión de VS Code.
- No existe integración con PyCharm.

Este documento describe el plan, no una implementación existente.
