# Revisión de la Fase 15 — Integración con VS Code

**Estado:** extensión implementada y probada a nivel de metadatos, lógica y
contrato con el compilador. No se ha podido abrir una ventana real de VS Code en
este entorno sin interfaz gráfica.

## 1. Alcance implementado

Extensión independiente en `editors/vscode-pyzen/` (JavaScript puro, sin
dependencias npm en tiempo de ejecución):

- **Reconocimiento del lenguaje:** `languages` de VS Code con extensión
  `.pyzen`, `language-configuration.json` (comentarios `#`, corchetes,
  auto-cierre, reglas de indentación) y gramática TextMate
  (`syntaxes/pyzen.tmLanguage.json`) para comentarios, cadenas con escapes,
  números en todas las bases, palabras clave, tipos, funciones de la biblioteca
  estándar, `self`, clases y funciones.
- **Diagnósticos:** ejecuta `pyzen check --format json` al abrir y guardar (o
  bajo demanda), convierte las posiciones 1-based del compilador a rangos
  0-based de VS Code, enruta cada diagnóstico a su archivo real (`file`) en
  proyectos multimódulo, publica código, severidad, mensaje, ayuda y etiquetas
  secundarias como información relacionada. Los diagnósticos se limpian al
  corregir errores o cerrar el documento.
- **Comandos:** `Pyzen: Check`, `Pyzen: Build`, `Pyzen: Run` y
  `Pyzen: Test Project` (terminal integrada, directorio del proyecto detectado
  por `pyzen.toml`).
- **Navegación:**
  - Ir a definición de clases, funciones, campos y variables del documento.
  - Hover con ayuda de funciones incorporadas, palabras clave y tipos.
  - Esquema de símbolos del documento.
- **Formateo básico:** elimina espacios finales y normaliza el salto de línea
  final; no reindenta.
- **Configuración:** `pyzen.compilerPath`, `pyzen.diagnostics.enabled`,
  `pyzen.diagnostics.onOpen` y `pyzen.diagnostics.onSave`.

## 2. Verificación

`cd editors/vscode-pyzen && node --test test/core.test.js test/package.test.js test/integration.test.js`
(compatible con Node 20/22/24/26, runner integrado, sin dependencias):

- Conversión de posiciones, enrutamiento multimódulo por archivo y tolerancia a
  JSON vacío/inválido/parcial.
- Índice de símbolos, definiciones, `wordAt`, hover y formateo.
- Búsqueda de la raíz del proyecto (`pyzen.toml`).
- Validación de `package.json`, gramática TextMate (regexes compilables) y
  `language-configuration.json`.
- **Contrato real con el compilador:** compila archivos válidos, inválidos y un
  proyecto multimódulo con error en un módulo importado usando el binario
  `pyzen`, y verifica que el JSON se mapea al archivo exacto de cada diagnóstico
  (se omite si el binario no está compilado).

Además, `fmt`, `clippy -D warnings`, `build` y la suite completa del compilador
siguen en verde.

## 3. Criterios de aceptación del plan

- [x] La extensión reconoce archivos `.pyzen`.
- [x] El usuario puede compilar desde el editor.
- [x] Los errores de tipos aparecen en la ubicación correcta.
- [x] La instalación está documentada.
- [x] La extensión no necesita Python.

## 4. Limitaciones conocidas

- Sin Language Server Protocol: diagnóstico al abrir/guardar, no en tiempo de
  edición.
- Ir a definición solo en el documento actual.
- Sin autocompletado.
- El formateo es mínimo porque el compilador aún no tiene formateador.
- No se ha instalado ni ejecutado la extensión dentro de una ventana real de
  VS Code en este entorno; las pruebas cubren todo lo verificable sin interfaz
  gráfica.
