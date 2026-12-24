# Referencia de la línea de comandos (`pyzen`)

**Estado:** implementada y verificada en `crates/pyzen-cli` (Pyzen 0.1.0).

El ejecutable oficial del compilador es `pyzen`. Permite crear proyectos,
comprobar tipos, inspeccionar la IR, compilar ejecutables nativos autónomos,
ejecutar programas y diagnosticar el entorno de compilación sin depender de
Python.

> Para instalar `pyzen` desde cero usando el paquete binario `.tar.gz`, consulta
> la [Guía de instalación](installation.md). Para organizar aplicaciones
> multimódulo y dependencias en `pyzen.toml`, consulta la
> [Guía de proyectos](projects-guide.md).

---

## 1. Puesta en marcha rápida

Si ya instalaste el paquete binario (`./install.sh`), `pyzen` está en
`~/.local/bin/pyzen`. Si trabajas desde el código fuente del repositorio:

```bash
# Compilar el compilador `pyzen` y la biblioteca nativa `libpyzen_runtime.a` en modo release
cargo build --workspace --release

# (Opcional) Añadir el binario `pyzen` a tu PATH actual
export PATH="$PWD/target/release:$PATH"

# Verificar que la instalación, el runtime y el enlazador del sistema funcionan
pyzen doctor
```

### Flujo completo en 30 segundos

```bash
pyzen new mi_proyecto
cd mi_proyecto
pyzen check
pyzen test
pyzen build
./build/mi_proyecto
pyzen run
```

---

## 2. Referencia de comandos

### 2.1. `pyzen --version` / `pyzen -V`

Muestra la versión instalada del compilador:

```bash
pyzen --version
# pyzen 0.1.0
```

### 2.2. `pyzen --help` / `pyzen help [comando]`

Muestra la ayuda general o la ayuda detallada de cualquier subcomando:

```bash
pyzen --help
pyzen help build
pyzen build --help
```

### 2.3. `pyzen new <directorio>`

Crea un proyecto inicial de Pyzen sin sobrescribir directorios no vacíos:

```bash
pyzen new mi_proyecto
```

Estructura generada:

```text
mi_proyecto/
├── .gitignore              # Ignora /build/
├── pyzen.toml              # Manifiesto del proyecto
├── src/
│   └── main.pyzen          # Punto de entrada tipado inicial
└── tests/
    └── smoke_test.pyzen    # Prueba inicial ejecutable con `pyzen test`
```

Formato de `pyzen.toml` (ver especificación completa en [modules.md](modules.md)):

```toml
[project]
name = "mi_proyecto"
version = "0.1.0"
entry = "src/main.pyzen"

[build]
optimization = 1

# Opcional: dependencias locales con verificación SemVer (genera pyzen.lock)
[dependencies]
# utilidades = "../utilidades"
# matematicas = { path = "../lib_matematicas", version = "0.1.0" }
```

### 2.4. `pyzen check [archivo_o_directorio]`

Ejecuta el análisis léxico, sintáctico, semántico/tipos y la verificación de IR
sin generar ningún ejecutable en disco.

```bash
# Dentro de un proyecto con pyzen.toml:
pyzen check

# Sobre un archivo suelto (ruta relativa o absoluta):
pyzen check main.pyzen

# Inspeccionar la IR verificada (sin optimizar -O0 vs optimizada -O1):
pyzen check main.pyzen --emit-ir -O0
pyzen check main.pyzen --emit-ir -O1

# Emitir diagnósticos en JSON RFC 8259 para editores / IDEs:
pyzen check main.pyzen --format json
```

### 2.5. `pyzen build [archivo_o_directorio]`

Compila un archivo `.pyzen` o proyecto `pyzen.toml` (resolviendo todos sus
módulos importados y dependencias locales) a un ejecutable nativo autónomo (o
archivo objeto `.o` con `--emit-obj`). Utiliza una caché incremental en
`build/.pyzen-cache` para omitir la regeneración de código nativo cuando ningún
módulo del grafo, manifiesto ni bandera de optimización ha cambiado.

```bash
# Compila el proyecto actual hacia build/<nombre_proyecto>:
pyzen build

# Compila un archivo suelto hacia build/main:
pyzen build main.pyzen

# Especifica la ruta exacta del ejecutable de salida:
pyzen build main.pyzen -o mi_programa

# Modo depuración sin optimizaciones (-O0):
pyzen build main.pyzen -O0 -o mi_programa_debug

# Emitir únicamente el archivo objeto relocalizable (.o) sin enlazar:
pyzen build main.pyzen --emit-obj -o main.o
```

### 2.6. `pyzen run [archivo_o_directorio] [-- <args...>]`

Compila el programa en un directorio temporal aislado y lo ejecuta de inmediato
heredando `stdin`, `stdout` y `stderr` (compatible con `input()` interactivo),
propagando su código de salida exacto.

```bash
pyzen run
pyzen run ejemplos/hola.pyzen
pyzen run -O0 main.pyzen
```

### 2.7. `pyzen test [archivo_o_directorio]`

Descubre, compila y ejecuta cada archivo de prueba en `tests/` (o archivos
`*_test.pyzen` / `test_*.pyzen`), informando cuántas pruebas pasaron o fallaron.

```bash
pyzen test
pyzen test tests/smoke_test.pyzen
```

### 2.8. `pyzen clean [directorio]`

Elimina de forma segura el directorio `build/` generado por Pyzen. Por
seguridad, `pyzen clean` verifica que exista el marcador `build/.pyzen-artifacts`
o un manifiesto `pyzen.toml` en la raíz antes de borrar `build/`, evitando
eliminar carpetas ajenas del usuario.

```bash
pyzen clean
```

### 2.9. `pyzen doctor`

Verifica la salud de la instalación local:

1. Presencia de la biblioteca estática `libpyzen_runtime.a`.
2. Disponibilidad del enlazador nativo del sistema (`cc` o `PYZEN_CC`).
3. Prueba real extremo a extremo (traducción con Cranelift, enlazado y
   ejecución nativa verificada).

```bash
pyzen doctor
```

---

## 3. Opciones comunes, variables de entorno y códigos de salida

### Opciones comunes

| Opción | Descripción |
| --- | --- |
| `-O0`, `--opt-level 0` | Modo depuración: desactiva optimizaciones de IR y Cranelift |
| `-O1`, `-O`, `--opt-level 1` | Modo optimizado conservador (por defecto) |
| `--format <text\|json>` | Diagnósticos legibles en terminal (`text`) o JSON RFC 8259 (`json`) en `stderr` |
| `--color <auto\|always\|never>` | Control de colores ANSI en diagnósticos de texto |

### Variables de entorno

| Variable | Uso |
| --- | --- |
| `PYZEN_CC` | Sobrescribe el compilador/enlazador C del sistema (`cc` por defecto) |
| `PYZEN_RUNTIME_LIB` | Ruta explícita a `libpyzen_runtime.a` (`pyzen_runtime.lib` en MSVC) |
| `NO_COLOR` | Si está definida, desactiva los colores ANSI cuando `--color auto` está activo |

### Códigos de salida

| Código | Significado |
| --- | --- |
| `0` | Comando completado con éxito |
| `1` | Error de compilación, verificación, archivo (`E7002`/`E7003`), `doctor` o ejecución (`E6xxx`) |
| `2` | Error de uso de la línea de comandos (`E7001`) |
