# Notas de versión — Pyzen v0.1.0

**Fecha:** 2026-12-24  
**Plataforma verificada:** Linux `x86-64` (`x86_64-unknown-linux-gnu`)  
**Licencia:** MIT

`v0.1.0` es la primera distribución empaquetada de extremo a extremo de
**Pyzen**: un lenguaje de programación con sintaxis familiar de Python, tipado
estático obligatorio sin inferencia implícita en declaraciones (`E0320`) y
compilación anticipada (AOT) a ejecutables nativos autónomos mediante Cranelift.

---

## 1. Contenido del paquete de distribución

El archivo `pyzen-v0.1.0-x86_64-unknown-linux-gnu.tar.gz` incluye:

- **`bin/pyzen`**: compilador AOT, verificador estático y gestor de proyectos
  (`check`, `build`, `run`, `new`, `test`, `clean`, `doctor`).
- **`lib/pyzen/libpyzen_runtime.a`**: runtime nativo de handles de 64 bits sobre
  arena y las 39 funciones tipadas de la biblioteca estándar nativa.
- **`share/pyzen/editors/vscode-pyzen/`**: extensión independiente de VS Code
  (gramática TextMate, diagnósticos JSON multimódulo, comandos de compilación,
  ir a definición, hover, esquema de símbolos y formateo básico).
- **`share/pyzen/editors/pycharm-pyzen/`**: instalador del bundle TextMate para
  PyCharm con autodetección de versión y copia de seguridad `.bak`.
- **`share/pyzen/examples/`**: 30 programas válidos de referencia y el proyecto
  multimódulo `calculadora`.
- **`install.sh`, `uninstall.sh`, `INSTALL.md`, `RELEASE_NOTES.md`, `LICENSE` y
  `MANIFEST.sha256`**: instalación/actualización con verificación criptográfica
  SHA-256 automática antes de copiar archivos.

---

## 2. Capacidades principales de Pyzen 0.1.0

- **Lenguaje y tipos estáticos:**
  - Tipos primitivos `int` (`i64` con detección de desbordamiento `E6002`),
    `float` (`f64` IEEE 754), `bool`, `str` (UTF-8 inmutable), `None`,
    `range`, `list[T]`, `tuple[...]` y clases nominales `class Nombre:`.
  - Anotaciones obligatorias en parámetros, tipos de retorno, campos de clase y
    primera asignación de toda variable (`E0320`), sin conversiones implícitas.
  - Análisis de flujo: inicialización definida de variables (`E2004`) y de todos
    los campos de clase en todas las rutas de `__init__` (`E2013`), retorno en
    todas las rutas (`E0304`) y código inalcanzable (`W2001`).
- **Módulos y proyectos:**
  - `import a.b [as alias]` y `from a.b import x [as y]` sobre grafos acíclicos
    (`E2010`), visibilidad privada por prefijo `_` (`E2011`), manifiesto
    `pyzen.toml`, dependencias locales con validación SemVer (`E2012`), bloqueo
    `pyzen.lock` y caché incremental `build/.pyzen-cache`.
- **IR verificada, optimizador y generación nativa:**
  - IR CFG monomórfica con verificador interno (`E4001`–`E4003`), optimizador
    conservador `-O0`/`-O1` consciente de trampas y backend nativo Cranelift
    (`0.121.2`) sin dependencia alguna de CPython en compilación ni ejecución.
- **Seguridad de implementación:**
  - `#![forbid(unsafe_code)]` en las 9 crates del compilador y la CLI; `unsafe`
    confinado exclusivamente a la frontera FFI `extern "C"` en `pyzen-runtime`.

---

## 3. Verificación de integridad

Comprueba el paquete descargado con:

```bash
sha256sum -c pyzen-v0.1.0-x86_64-unknown-linux-gnu.tar.gz.sha256
```

Además, `./install.sh` (o `./install.sh --verify`) valida `MANIFEST.sha256`
contra cada archivo interno antes de instalar o actualizar.

---

## 4. Limitaciones conocidas de la versión 0.1.0

- **Plataformas:** solo Linux `x86-64` está verificado en esta versión; Windows
  `x86-64` y macOS `ARM64` requerirán verificación dedicada de compilador,
  runtime y enlazador antes de publicarse como soportadas.
- **Memoria:** el runtime de 0.1 utiliza una arena por proceso que libera la
  memoria al finalizar el ejecutable (los procesos de larga duración con
  asignaciones ilimitadas en bucle acumularán memoria hasta terminar).
- **POO:** clases sin herencia, sin protocolos/interfaces y sin operadores
  implícitos `==`/`!=` sobre instancias.
- **Excepciones y funciones de orden superior:** no hay `try`/`except`,
  `lambda`, `async`/`await`, generadores ni diccionarios/conjuntos en 0.1.
- **Editores:** aún no existe servidor LSP; los diagnósticos en VS Code se
  actualizan al abrir, guardar o ejecutar `Pyzen: Check`.
