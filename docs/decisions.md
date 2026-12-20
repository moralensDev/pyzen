# Decisiones de diseño

Este documento registra decisiones arquitectónicas y semánticas importantes.
Cada decisión incluye contexto, elección, consecuencias y estado.

Estados:

- **Aceptada:** aplicada en el código o en la especificación de esta entrega.
- **Propuesta:** documentada para revisión; no se implementará sin confirmación
  si afecta a la semántica.
- **Diferida:** se decide en una fase posterior.

---

## ADR-0001 — Workspace de Cargo con crates consolidadas por frontera real

**Estado:** aceptada.

**Contexto:** el plan inicial enumeraba 14 crates muy granulares (por ejemplo,
separando `types` de `sema` y `codegen` de `linker`). Una fragmentación
excesiva en etapas tempranas introduce acoplamiento artificial y fricción con
las reglas de tipos de Rust.

**Decisión:** organizar el workspace en crates con fronteras reales y añadirlas
solo cuando tengan implementación y pruebas:

- Frontend: `pyzen-source`, `pyzen-diagnostics`, `pyzen-lexer`, `pyzen-ast`,
  `pyzen-parser` y `pyzen-sema` (que consolida sistema de tipos y análisis
  semántico).
- Backend futuro: `pyzen-ir`, `pyzen-codegen` (Cranelift + enlazado),
  `pyzen-runtime` y `pyzen-cli`.

**Consecuencias:**

- El workspace compila y se prueba en cada fase sin crates vacías.
- Menor duplicación y acoplamiento entre tipos y comprobador semántico.

---

## ADR-0002 — Spans en bytes y líneas/columnas en escalares Unicode

**Estado:** aceptada.

**Contexto:** los diagnósticos deben señalar texto UTF-8 correctamente.

**Decisión:** `Span` almacena offsets de bytes (`usize`). `LineIndex` convierte
offsets a línea/columna contando escalares Unicode. Los diagnósticos muestran
línea y columna base 1.

**Consecuencias:**

- Los spans son estables aunque se recorra el texto por bytes.
- La conversión a columna es más costosa, pero solo ocurre al renderizar.
- Los offsets deben estar en límites de carácter; se valida al convertir.

---

## ADR-0003 — Sin dependencias externas en las crates fundacionales

**Estado:** aceptada.

**Contexto:** el plan exige evitar dependencias innecesarias.

**Decisión:** `pyzen-source` y `pyzen-diagnostics` no usan dependencias
externas. La serialización JSON y el color se añadirán cuando sean necesarios.

**Consecuencias:**

- Build rápido y reproducible.
- Menos superficie de auditoría.
- El renderizado se implementa a mano y se prueba con exactitud.

---

## ADR-0004 — Toolchain fijada

**Estado:** aceptada.

**Contexto:** se necesita reproducibilidad entre máquinas y CI.

**Decisión:** fijar Rust 1.99.1 en `rust-toolchain.toml` con `rustfmt` y
`clippy`. El `rust-version` mínimo declarado es 1.85 por la edición 2024.

**Consecuencias:**

- CI y desarrollo usan la misma versión.
- Actualizar la toolchain es un cambio explícito.
- Los contribuyentes deben usar `rustup`.

---

## ADR-0005 — Lints de workspace y política de `unsafe`

**Estado:** aceptada.

**Contexto:** el plan exige buenas prácticas y prohibir `unsafe` salvo que sea
imprescindible y esté justificado (por ejemplo, en el futuro runtime nativo o
en la frontera FFI/ABI con Cranelift).

**Decisión:** configurar `unsafe_code = "deny"`, `missing_docs = "warn"` y
`clippy::all = "warn"` en el workspace, y añadir `#![forbid(unsafe_code)]` en
todas las crates puras del compilador (`pyzen-source`, `pyzen-diagnostics`,
`pyzen-lexer`, `pyzen-ast`, `pyzen-parser`, `pyzen-sema`). CI ejecuta Clippy con
`-D warnings`.

**Consecuencias:**

- El frontend tiene prohibido `unsafe` de forma estricta (`forbid`).
- El futuro runtime podrá encapsular bloques `unsafe` puntuales y documentados
  sin romper toda la configuración del workspace.
- Las APIs públicas deben documentarse y CI falla ante avisos de Clippy.

---

## ADR-0006 — Sin conversiones implícitas

**Estado:** aceptada.

**Contexto:** el plan exige conversiones explícitas "cuando corresponda". La
mezcla de `int` y `float` es común en Python, pero `f64` no representa
exactamente todos los `i64`.

**Decisión:** no hay conversiones implícitas, ni siquiera `int -> float`. Las
operaciones mezcladas son errores de tipos. `/` sobre dos enteros produce
`float` como regla del operador.

**Consecuencias:**

- Mayor explicitud y menos pérdida silenciosa.
- Programas más explícitos: `float(x) + y`.

---

## ADR-0007 — `bool` es distinto de `int`

**Estado:** aceptada.

**Contexto:** en Python `bool` es subtipo de `int`; `True + 1` es válido.

**Decisión:** `bool` no participa en aritmética y no se convierte
implícitamente en `int`. Las condiciones deben ser `bool`.

**Consecuencias:**

- Reglas más claras.
- Diferencias con Python documentadas.
- `int(True)` no se admite en 0.1.

---

## ADR-0008 — Enteros de 64 bits con desbordamiento comprobado

**Estado:** aceptada.

**Contexto:** Python usa enteros de precisión arbitraria. Un backend nativo
inicial necesita un tamaño fijo.

**Decisión:** `int` es `i64`; el desbordamiento en suma, resta, multiplicación,
negación unaria y división entera o resto de `i64::MIN` entre `-1` termina el
proceso con `E6002`. La división por cero también es un error.

**Consecuencias:**

- Implementación directa en Cranelift.
- Diferencia con Python para valores grandes.
- Los enteros grandes se posponen a una fase posterior.

---

## ADR-0009 — Arena por proceso en 0.1

**Estado:** aceptada.

**Contexto:** se necesita una estrategia de memoria concreta para cadenas,
listas y tuplas.

**Decisión:** asignar objetos en una arena que se libera al terminar el
proceso. No hay liberación individual ni recolector de basura. Si la arena no
puede reservar memoria, el proceso termina con `E6004`.

**Consecuencias:**

- Sencillez y ausencia de errores de liberación.
- Consumo de memoria proporcional a las asignaciones.
- No apto para programas de larga duración.
- La evolución a conteo de referencias o GC se decide con datos.

---

## ADR-0010 — Ámbito de función con lectura segura de globales

**Estado:** aceptada.

**Contexto:** Python usa ámbito de función y permite leer constantes o variables
de nivel módulo dentro de funciones sin `global`, mientras que asignar un nombre
dentro de una función crea una variable local.

**Decisión:** las variables viven en el ámbito de la función completa. Las
funciones pueden **leer** variables del ámbito de módulo siempre que no estén
sombreadas localmente y que estén definidamente asignadas antes de que se
invoque la función en el nivel superior (y al final del módulo). Asignar un
nombre `x = ...` o `x: T = ...` dentro de una función declara/modifica una
variable local `x` en esa función (no existe `global` en 0.1).

**Consecuencias:**

- Se conserva la ergonomía natural de Python para constantes y configuración de
  nivel módulo.
- Se evita estado global reasignado implícitamente desde funciones.
- El análisis estático garantiza que ninguna llamada lea una variable global
  sin inicializar (`E2003`).

---

## ADR-0011 — Sin excepciones de usuario en 0.1

**Estado:** aceptada.

**Contexto:** el plan pide definir el comportamiento de excepciones, pero el
alcance inicial no incluye `try`/`except`.

**Decisión:** no hay excepciones de usuario. Los errores de runtime terminan el
proceso con un diagnóstico y código 1.

**Consecuencias:**

- Runtime y backend más simples.
- `input` al EOF devuelve `""` en lugar de lanzar `EOFError`.
- Las excepciones se diseñarán en una fase posterior.

---

## ADR-0012 — Un archivo por programa en 0.1

**Estado:** aceptada.

**Contexto:** el sistema de módulos se especifica en la Fase 12.

**Decisión:** 0.1 compila un único archivo `.pyzen`. `import` está reservado y
produce un error de "no admitido" (`E1007`).

**Consecuencias:**

- No hay resolución de módulos ni ciclos.
- La CLI y el proyecto se simplifican.
- Los módulos se añaden después de estabilizar el lenguaje.

---

## ADR-0013 — Referencias hacia adelante entre funciones

**Estado:** aceptada.

**Contexto:** en Python una función debe existir en el momento de la llamada.
En un lenguaje compilado con funciones no first-class, se pueden recolectar
todas las firmas antes de compilar.

**Decisión:** las funciones del módulo son visibles en todo el módulo,
independientemente del orden de definición.

**Consecuencias:**

- Se permite recursión mutua.
- Difiere de Python si se llama a una función antes de su `def` en el nivel
  superior.
- El compilador puede recolectar firmas en una primera pasada.

---

## ADR-0014 — Diagnósticos en español para 0.1

**Estado:** aceptada.

**Contexto:** la especificación y los ejemplos están en español; el proyecto
podría internacionalizarse.

**Decisión:** los mensajes de diagnóstico visibles para el usuario están en
español. Los identificadores y el código fuente del compilador están en inglés.
Los códigos son neutrales.

**Consecuencias:**

- Coherencia con la documentación actual.
- La localización se pospone.
- Cambiar a inglés es un cambio de mensajes, no de códigos.

---

## ADR-0015 — Licencia MIT

**Estado:** aceptada.

**Contexto:** el plan exige un archivo `LICENSE` pero no especifica licencia.

**Decisión:** licencia MIT.

**Consecuencias:**

- Licencia permisiva y sencilla.
- Si se prefiere dual MIT/Apache-2.0, se puede cambiar antes de publicar.
- Los contribuyentes aceptan la licencia del proyecto.

---

## ADR-0016 — Listas mutables por índice con longitud fija en 0.1

**Estado:** aceptada.

**Contexto:** las listas completamente inmutables dificultan algoritmos básicos
al estilo Python, pero redimensionar listas (`append`/`pop`) requiere sintaxis
de métodos (`.`) y realojamiento dinámico. En cambio, la mutación en sitio por
índice (`xs[i] = valor`) mantiene la longitud fija en la arena y no requiere
atributos ni métodos.

**Decisión:** en 0.1 las listas `list[T]` permiten lectura, medición (`len`) y
mutación de elementos por índice (`xs[i] = valor`) verificando estáticamente
`i: int` y `valor: T`. El redimensionamiento dinámico (`append`, `pop`) se
pospone hasta introducir métodos y un modelo de memoria con liberación.

**Consecuencias:**

- Se pueden implementar algoritmos imperativos sobre arreglos/listas en 0.1.
- Compatible directamente con la arena de 0.1 sin realojar memoria.
- Las tuplas y cadenas siguen siendo estrictamente inmutables.

---

## ADR-0017 — `range` de 1 a 3 argumentos

**Estado:** aceptada.

**Contexto:** en Python es habitual usar `range(stop)`, `range(start, stop)` y
`range(start, stop, step)`. Como `range` ya se modela como un builtin con regla
de tipado dedicada, admitir 1, 2 o 3 argumentos `int` apenas añade complejidad
al frontend y mejora notablemente la expresividad de los bucles `for`.

**Decisión:** 0.1 admite `range(stop: int) -> range`,
`range(start: int, stop: int) -> range` y
`range(start: int, stop: int, step: int) -> range`. En ejecución, `step == 0`
terminará con error de runtime (`E6001`).

**Consecuencias:**

- Se admiten bucles con inicio arbitrario, paso distinto de 1 y recorridos
  descendentes.
- Cualquier aridad fuera de `1..=3` produce `E0309`; cualquier argumento no
  `int` produce `E0302`.

---

## ADR-0018 — Formato de diagnóstico y etiquetas

**Estado:** aceptada.

**Contexto:** se necesita un formato legible y comprobable.

**Decisión:** usar un formato inspirado en rustc, con severidad, código,
ubicación, líneas de contexto, etiquetas y notas/ayudas. El renderizador de 0.1
no usa color y soporta etiquetas multilínea de forma limitada.

**Consecuencias:**

- Las pruebas comparan el texto exacto.
- El formato se puede ampliar sin cambiar el modelo.
- La salida JSON y el color se añadirán después.

---

## ADR-0019 — Sin `unwrap()` en rutas de entrada no confiable

**Estado:** aceptada.

**Contexto:** el plan lo exige.

**Decisión:** usar `Result`, `Option` y diagnósticos. Los `unwrap()`/`expect()`
solo se permiten en pruebas o en invariantes internas documentadas.

**Consecuencias:**

- Más código explícito.
- Menos pánicos ante entradas malformadas.

---

## ADR-0020 — No implementar fases futuras de forma ficticia

**Estado:** aceptada.

**Contexto:** el plan lo exige repetidamente.

**Decisión:** no se crean funciones vacías, stubs que devuelvan éxito ni
pruebas que solo comprueben que una función existe. Cada componente
implementado tiene comportamiento real y pruebas.

**Consecuencias:**

- El progreso es más lento pero verificable.
- Las limitaciones se documentan en lugar de ocultarse.

---

## ADR-0021 — Backend Cranelift 0.121.2 y ABI nativa de primitivos (Fase 7)

**Estado:** aceptada.

**Contexto:** la Fase 7 requiere traducir `pyzen-ir` a código máquina nativo y
emitir archivos objeto `.o` comenzando por tipos primitivos (`int`, `float`,
`bool` y `None`/`unit`), sin introducir `unsafe` en el compilador ni colisionar
con símbolos de `libc` cuando llegue el enlazado en la Fase 8.

**Decisión:**

1. Utilizar la familia estable `cranelift-* = "0.121.2"` (`cranelift-codegen`,
   `cranelift-frontend`, `cranelift-module`, `cranelift-object`,
   `cranelift-native`) y `target-lexicon = "0.13.6"`, compatibles tanto con
   `rust-version = "1.85"` como con la toolchain fijada `1.99.1`.
2. Mantener `#![forbid(unsafe_code)]` en `pyzen-codegen`.
3. Mapear los tipos primitivos de `pyzen-ir` a tipos escalares de Cranelift:
   - `IrType::Int` -> `I64` (8 bytes, aritmética con desbordamiento comprobado
     `E6002` y división/módulo con semántica de piso de Python y chequeo de
     cero `E6001`).
   - `IrType::Float` -> `F64` (8 bytes IEEE-754, con chequeo explícito de
     divisor `0.0` `E6001`).
   - `IrType::Bool` -> `I8` (1 byte, `0` o `1`).
   - `IrType::Unit` -> `I8` (1 byte constante `0` en expresiones/variables;
     `void` en el punto de entrada exportado `pyzen_module_init`).
4. Prefijar las funciones de usuario con `pyzen_fn_<nombre>` y las globales con
   `pyzen_global_<id>_<nombre>` para impedir colisiones con `main` o `libc`, e
   importar símbolos estables del futuro runtime (`pyzen_rt_print_*`,
   `pyzen_rt_trap_*`).
5. Rechazar limpiamente con `E5001` los tipos de arena (`str`, `list[T]`,
   `tuple[...]`, `range`) hasta implementar `pyzen-runtime` en la Fase 8.

**Consecuencias:**

- Los programas numéricos y booleanos compilan hoy a archivos objeto ELF/nativos
  reales y verificables sin `unsafe`.
- La frontera ABI con `pyzen-runtime` (Fase 8) queda definida y probada con
  anticipación.

---

## ADR-0022 — Arena de handles de 64 bits y enlazado estático de `pyzen-runtime` (Fase 8)

**Estado:** aceptada.

**Contexto:** la Fase 8 requiere representar `str`, `list[T]`, `tuple[...]` y
`range` en tiempo de ejecución, formatear diagnósticos `E6001`–`E6005` con
ubicación exacta incluso fuera del directorio del compilador y generar
ejecutables autónomos sin Python.

**Decisión:**

1. Representar los valores de arena (`str`, `list[T]`, `tuple[...]`, `range`) en
   la ABI nativa como **handles enteros opacos de 64 bits (`u64` / `I64`)** que
   indexan tablas verificadas en `pyzen_runtime::arena::RuntimeState` (con el
   handle `0` reservado como centinela vacío seguro para cada categoría).
2. Almacenar los elementos de `list[T]` y `tuple[...]` en ranuras uniformes de
   64 bits (`u64`), empaquetando `float` mediante `bitcast` IEEE-754 y
   `bool`/`None` mediante extensión cero desde `I8`.
3. Mantener `#![forbid(unsafe_code)]` en `pyzen-codegen` y en los submódulos
   `arena`, `format` y `trap` de `pyzen-runtime`, aislando `unsafe` únicamente
   en la frontera `extern "C"` de `crates/pyzen-runtime/src/lib.rs`.
4. Incrustar en `.rodata` del ejecutable el nombre y texto del archivo fuente
   para que `pyzen-runtime` renderice diagnósticos `E6001`–`E6005` completos
   mediante `pyzen-diagnostics` sin necesitar el archivo `.pyzen` en disco.
5. Compilar `pyzen-runtime` como `staticlib` (`libpyzen_runtime.a`) y enlazarlo
   junto al objeto de Cranelift mediante el driver C del sistema (`cc` +
   `-lpthread -ldl -lm`).

**Consecuencias:**

- Cero desreferencias de punteros crudos para objetos del lenguaje y cero riesgo
  de *use-after-free* o *null dereference*.
- Los ejecutables generados son binarios nativos autónomos que funcionan en
  cualquier directorio (`/tmp`, otro equipo Linux `x86-64`) sin Python ni Rust.

---

## ADR-0023 — Optimizaciones conservadoras sobre `pyzen-ir` y niveles `O0`/`O1` (Fase 9)

**Estado:** aceptada.

**Contexto:** la Fase 9 exige optimizar la IR y la generación de código máquina
sin alterar jamás la semántica observable del lenguaje (efectos secundarios de
E/S o mutación, semántica IEEE-754 de `float` como `NaN != NaN`, ni trampas de
ejecución `E6001`–`E6005` con su `Span` original) y manteniendo un modo de
depuración sin optimizar.

**Decisión:**

1. Introducir `OptLevel` (`OptLevel::None` para depuración `-O0` y
   `OptLevel::Speed` por defecto `-O1`) en `pyzen-ir` y reexportarlo en
   `pyzen-codegen`, sincronizando tanto los pases sobre `IrModule` como el flag
   `opt_level` (`"none"` vs `"speed"`) del `TargetIsa` de Cranelift.
2. Ejecutar en `OptLevel::Speed` un pipeline iterativo de punto fijo acotado
   sobre cada función de `pyzen-ir`:
   - Propagación de constantes (temporales, locales y globales de entrada) y
     reenvío *store-to-load* / cargas redundantes dentro del bloque básico.
   - Plegado de constantes consciente de trampas (`checked_*` en `i64`,
     semántica de piso de Python en `//` y `%`, exclusión de divisores cero y
     conversiones `int(float)` fuera de rango).
   - Simplificación algebraica exacta en `int`, `bool` y `str` (respetando
     `NaN` y `-0.0` en `float`) y CSE local con normalización conmutativa.
   - Plegado de ramas constantes, salto de trampolines vacíos, eliminación de
     bloques inalcanzables y fusión de bloques lineales con único predecesor.
   - Eliminación de instrucciones muertas (DCE) restringida exclusivamente a
     operaciones puras garantizadas libres de trampa.
3. Ejecutar siempre `verify_module` antes y después de `optimize_module` para
   garantizar por construcción que ningún pase rompa los invariantes de la IR.

**Consecuencias:**

- El código generado en `-O1` elimina cálculos redundantes, constantes y ramas
  muertas manteniendo intactos todos los diagnósticos estáticos y de ejecución.
- El modo `-O0` (`OptLevel::None`) ofrece traducción directa para depuración y
  comparación diferencial automatizada contra `-O1`.

---

## ADR-0024 — CLI `pyzen` sin dependencias externas, manifiesto `pyzen.toml` inicial y limpieza segura (Fase 10)

**Estado:** aceptada.

**Contexto:** la Fase 10 requiere exponer el compilador mediante el ejecutable
de terminal `pyzen` con comandos de desarrollo (`--version`, `check`, `build`,
`run`, `new`, `test`, `clean`, `doctor`), salida clara en español, soporte para
editores (`--format json`, códigos de salida `0`/`1`/`2`) y protección contra
borrados accidentales en `pyzen clean`.

**Decisión:**

1. Implementar `crates/pyzen-cli` con `#![forbid(unsafe_code)]` y **cero
   dependencias externas**, usando un analizador de argumentos propio y
   `std::io::IsTerminal` para garantizar control exacto sobre los mensajes en
   español, los diagnósticos `E7001` y el código de salida `2` en errores de
   uso.
2. Soportar tanto archivos `.pyzen` individuales (rutas relativas o absolutas)
   como proyectos con manifiesto `pyzen.toml` (`[project]` `name`, `version`,
   `entry`; `[build]` `optimization`), alineado desde ya con el esquema de la
   futura Fase 12.
3. Escribir siempre los diagnósticos del compilador (`text`, ANSI o `json`) en
   `stderr` para que `stdout` permanezca reservado a la salida del programa en
   `pyzen run` o a la inspección de IR en `--emit-ir`.
4. Marcar todo directorio `build/` creado por Pyzen con un archivo centinela
   `build/.pyzen-artifacts`, de modo que `pyzen clean` solo elimine directorios
   `build/` generados por la herramienta o pertenecientes a un proyecto con
   `pyzen.toml`.

**Consecuencias:**

- Se completa el **Hito D (Lenguaje utilizable)** sin inflar el árbol de
  dependencias ni el tiempo de compilación.
- Las futuras extensiones de VS Code y PyCharm (Fases 15–16) disponen desde hoy
  de una interfaz CLI estable (`pyzen check --format json` y códigos `0`/`1`/`2`).

---

## ADR-0025 — Biblioteca estándar tipada de primera versión en el preludio nativo (Fase 11)

**Estado:** aceptada.

**Contexto:** la Fase 11 requiere proporcionar consola (`stdout`/`stderr`),
cadenas UTF-8, operaciones dinámicas sobre listas, conversión desde tuplas,
análisis numérico de texto, matemáticas básicas, manejo explícito de invariantes
y acceso básico a archivos sin depender de Python y antes de introducir
importaciones multimódulo (Fase 12) o métodos de clases (Fase 13).

**Decisión:**

1. Exponer las funciones de la biblioteca estándar 0.1 en el preludio tipado con
   precedencia inferior a las funciones definidas por el usuario, monomorfizando
   en `pyzen-ir` las funciones sobrecargadas (`eprint`, `abs`, `min`, `max`,
   `sum`) y operando uniformemente sobre ranuras de 64 bits en la arena para las
   operaciones polimórficas de listas (`list_push`, `list_pop`, `list_concat`,
   `list_slice`, `tuple_to_list`).
2. Separar las conversiones numéricas directas (`int(float)`, `float(int)`) del
   análisis falible de cadenas (`parse_int(str)`, `parse_float(str)`),
   conservando `E0307` en `int("12")` y `float("1.0")` y reportando diagnósticos
   estructurados en tiempo de ejecución mediante dos nuevos códigos estables:
   - `E6006`: aserción fallida (`assert_true`) o `panic`.
   - `E6007`: error de valor, dominio o formato (`parse_int`, `parse_float`,
     `ord`, `chr`, `str_split` con separador vacío, `sqrt` negativo, `pow_int`
     con exponente negativo, `clamp_*` con `min > max`).
3. Implementar toda la lógica en `crates/pyzen-runtime/src/arena.rs` y
   `crates/pyzen-runtime/src/stdlib.rs` bajo `#![forbid(unsafe_code)]`, dejando
   en `lib.rs` únicamente envoltorios `extern "C"` de una línea, y excluir
   `LenList` del CSE local en `pyzen-ir::opt` dado que `list_push` y `list_pop`
   modifican la longitud de una lista en sitio.

**Consecuencias:**

- Pyzen dispone de una biblioteca estándar práctica y completamente nativa para
  programas reales de consola, procesamiento de texto, algoritmos y archivos.
- En la Fase 12, el sistema de módulos podrá ofrecer además espacios de nombres
  (`math`, `fs`, `str`) apoyándose directamente en estas primitivas verificadas.

---

## ADR-0026 — Grafo DAG multimódulo, visibilidad `_`, dependencias locales y `pyzen.lock` (Fase 12)

**Estado:** aceptada.

**Contexto:** la Fase 12 requiere escalar Pyzen desde programas de un solo
archivo a proyectos estructurados con múltiples archivos `.pyzen`, subdirectorios,
dependencias locales reproducibles en `pyzen.toml`, control de versiones SemVer,
archivo de bloqueo y compilación incremental, manteniendo diagnósticos exactos
tanto en compilación como en tiempo de ejecución y sin introducir `pyzen-sema`
como dependencia directa de `pyzen-codegen`.

**Decisión:**

1. **Grafo de importación acíclico (DAG) de nivel superior:** admitir
   `import a.b [as alias]` y `from a.b import sym [as alias], ...` únicamente en
   el nivel superior de cada módulo, prohibiendo `from m import *`, importaciones
   relativas y ciclos (`E2010` con cadena completa del ciclo).
2. **Visibilidad explícita por prefijo `_` (`E2011`) y aislamiento por paquete:**
   los símbolos de nivel superior con prefijo `_` son privados a su módulo; las
   variables globales importadas son de solo lectura fuera de su módulo; no hay
   reexportación implícita; y los submódulos internos de una dependencia local
   `dep` reciben el identificador canónico `dep.<submod>` para impedir colisiones
   con módulos homónimos del proyecto consumidor.
3. **Bajada unificada en `pyzen-ir` con `SourceFile` compuesto:** reexportar
   `CheckedModule` desde `pyzen-ir` y bajar el orden topológico de módulos a un
   único `IrModule` verificado (`mod::sym`) con mangling ASCII libre de
   colisiones en `pyzen-codegen` (`pyzen_mfn_...`, `pyzen_mglobal_...`) y un
   `SourceFile` compuesto con desplazamiento de bytes para que las trampas en
   tiempo de ejecución (`E6001`–`E6007`) señalen la línea exacta del módulo
   importado.
4. **Dependencias locales, SemVer, `pyzen.lock` y caché incremental:** validar
   versiones `MAYOR.MENOR.PARCHE` (`E2012`), generar `pyzen.lock` con sumas
   `fnv1a64` deterministas y almacenar en `build/.pyzen-cache` la huella digital
   de todo el grafo transitivo de módulos, manifiestos y nivel de optimización.

**Consecuencias:**

- Los proyectos multimódulo se benefician automáticamente de las optimizaciones
  de `pyzen-ir` y producen un único binario nativo autónomo con diagnósticos de
  origen exactos.
- La sintaxis posfija `.attr` y `.method(...)` queda lista en el AST y el parser
  para soportar clases, campos y métodos en la Fase 13.
