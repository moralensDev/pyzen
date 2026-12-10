# Arquitectura del compilador Pyzen

**Estado:** propuesta arquitectónica; solo las crates fundacionales están
implementadas.

## 1. Visión general

```text
archivo .pyzen
    │
    ▼
pyzen-source        archivo, spans, línea/columna
    │
    ▼
pyzen-lexer         tokens, indentación, errores léxicos
    │
    ▼
pyzen-parser        AST, recuperación de errores
    │
    ▼
pyzen-ast           nodos sintácticos
    │
    ▼
pyzen-sema          símbolos, ámbitos, análisis semántico
    │
    ▼
pyzen-types         representación y reglas de tipos
    │
    ▼
pyzen-ir            IR propia verificable
    │
    ▼
pyzen-optimizer     optimizaciones conservadoras
    │
    ▼
pyzen-codegen       traducción a Cranelift
    │
    ▼
pyzen-linker        archivo objeto + runtime -> ejecutable
    │
    ▼
ejecutable nativo
```

`pyzen-diagnostics` es transversal: todos los componentes producen
diagnósticos con el mismo modelo.

`pyzen-compiler` orquesta las fases. `pyzen-cli` es la interfaz de usuario.
`pyzen-project` gestiona proyectos multiarchivo en fases posteriores.

## 2. Principios arquitectónicos

1. **Separación de responsabilidades:** cada crate tiene una función concreta.
2. **Sin duplicación:** los tipos, spans y diagnósticos viven en un único lugar.
3. **Sin acoplamiento al AST en el backend:** la IR es la frontera.
4. **Verificación antes de generar código:** la IR debe validarse.
5. **Errores estructurados:** nada de pánicos para entradas no confiables.
6. **Dependencias mínimas:** las crates fundacionales no usan dependencias
   externas.
7. **Sin `unsafe` en el compilador:** el workspace lo prohíbe.
8. **Evolución incremental:** no se implementan fases futuras de forma ficticia.

## 3. Crates

### 3.1. Implementadas

#### `pyzen-source`

Responsabilidad:

- Representar un archivo fuente (`SourceFile`).
- Representar rangos de bytes (`Span`).
- Convertir offsets a línea y columna (`LineIndex`, `LineCol`).
- Proporcionar el texto de una línea y un span.
- Gestionar UTF-8 y CRLF sin perder posiciones.

No conoce tokens, AST ni diagnósticos.

#### `pyzen-diagnostics`

Responsabilidad:

- Modelo de diagnóstico (`Diagnostic`, `Severity`, `Label`).
- Catálogo de códigos estables.
- Renderizado en terminal a partir de `SourceFile`.
- Base para una futura salida estructurada para editores.

No conoce el lexer ni el parser. Cualquier fase puede construir diagnósticos.

### 3.2. Planificadas

| Crate | Responsabilidad | Fase |
| --- | --- | --- |
| `pyzen-lexer` | Texto -> tokens, indentación | 3 |
| `pyzen-ast` | Nodos del AST | 4 |
| `pyzen-parser` | Tokens -> AST, recuperación | 4 |
| `pyzen-types` | Representación y reglas de tipos | 5 |
| `pyzen-sema` | Símbolos, ámbitos, comprobaciones | 5 |
| `pyzen-ir` | IR, verificador, formato textual | 6 |
| `pyzen-optimizer` | Optimizaciones conservadoras | 9 |
| `pyzen-codegen` | IR -> Cranelift | 7 |
| `pyzen-linker` | Objeto + runtime -> ejecutable | 8 |
| `pyzen-runtime` | Soporte en tiempo de ejecución | 8 |
| `pyzen-stdlib` | Biblioteca estándar | 11 |
| `pyzen-compiler` | Orquestación del pipeline | 5-10 |
| `pyzen-cli` | CLI `pyzen` | 10 |
| `pyzen-project` | Proyectos y módulos | 12 |

No se crearán crates vacías. Cada crate se añadirá cuando tenga una
responsabilidad y pruebas reales.

## 4. Flujo de datos

### 4.1. Entrada

La CLI (o una API) recibe una ruta. `pyzen-source` carga el archivo como UTF-8,
conserva el nombre y construye un `LineIndex`.

### 4.2. Lexer

El lexer recorre bytes y produce tokens con `Span`. Debe:

- Reconocer literales, nombres, palabras clave y operadores.
- Emitir `NEWLINE`, `INDENT`, `DEDENT` y `EOF`.
- Detectar indentación inválida, cadenas sin cerrar, escapes inválidos y
  literales fuera de rango.
- No modificar el texto fuente.

El lexer no interpreta la semántica de tipos.

### 4.3. Parser

El parser consume tokens y construye un AST con spans. Debe:

- Respetar la precedencia de la gramática.
- Validar la estructura de bloques.
- Recuperarse de errores para reportar varios diagnósticos.
- No ejecutar código ni resolver nombres.

### 4.4. Análisis semántico y tipos

Se hace en dos pasadas:

1. **Recolección:** variables y firmas de funciones del módulo.
2. **Comprobación:** cuerpos de funciones y código de nivel superior.

Se construyen tablas de símbolos, se resuelven nombres, se comprueban tipos,
asignaciones, llamadas, retornos y flujo de asignación definida.

Los errores de tipos impiden continuar al backend.

### 4.5. IR

La IR representa operaciones ya verificadas:

- Funciones y bloques básicos.
- Valores temporales y variables.
- Constantes.
- Operaciones aritméticas y comparaciones.
- Llamadas y retornos.
- Saltos condicionales e incondicionales.

Debe tener un verificador que compruebe:

- Bloques bien formados.
- Uso de valores definidos.
- Tipos de operandos.
- Terminadores.
- Consistencia de firmas.

La IR no depende de los nodos del AST.

### 4.6. Backend

El backend traduce IR a Cranelift. Estrategia inicial:

1. Funciones con tipos primitivos (`int`, `float`, `bool`).
2. Aritmética y comparaciones.
3. Flujo de control.
4. Llamadas y retornos.
5. Archivos objeto.

Las cadenas, listas, tuplas y clases se añaden después de que los primitivos
sean correctos y estén probados.

### 4.7. Enlazado y runtime

El linker combina el objeto generado con el runtime de Pyzen y las bibliotecas
del sistema necesarias. El ejecutable no debe necesitar Python.

El runtime implementa:

- Inicialización y finalización.
- Entrada/salida.
- Cadenas y colecciones.
- Errores en tiempo de ejecución.
- Gestión de memoria (arena en 0.1).

## 5. Diagnósticos y recuperación

Todos los componentes usan `pyzen-diagnostics`.

Reglas:

- Cada error tiene un código estable.
- Cada diagnóstico incluye un span primario cuando es posible.
- Los mensajes son claros y accionables.
- Las sugerencias son opcionales.
- Los errores de una fase no se convierten en pánicos.
- El parser intenta recuperarse para reportar más de un error.
- El compilador no genera código si hay errores.

Formato de referencia:

```text
error[E0301]: tipo incompatible en la asignación
 --> main.pyzen:4:13
  |
4 | edad: int = "veinte"
  |             ^^^^^^^^ se esperaba int, se recibió str
  |
  = ayuda: proporciona un valor entero o cambia el tipo declarado
```

## 6. Representación intermedia

La IR será propia, no una copia del AST ni directamente Cranelift IR.

Diseño inicial propuesto:

```text
Module
├── funciones
│   ├── nombre
│   ├── firma
│   ├── bloques básicos
│   │   ├── parámetros
│   │   ├── instrucciones
│   │   └── terminador
└── constantes
```

Instrucciones previstas:

```text
const
add, sub, mul, div, floor_div, rem
cmp_eq, cmp_ne, cmp_lt, cmp_le, cmp_gt, cmp_ge
not, and, or
call
return
jump
branch
```

La IR tendrá:

- Verificador interno.
- Representación textual para depuración y pruebas.
- Invariantes documentadas.
- Sin dependencia de Cranelift en su definición.

## 7. Backend Cranelift

Decisiones:

- Versiones de Cranelift fijadas y compatibles con la toolchain.
- Representación de `int` como `i64`.
- Representación de `float` como `f64`.
- Representación de `bool` como `i8` o `i64` en la ABI interna, documentada.
- Comprobación de desbordamiento de enteros.
- Comprobación de división por cero.
- Llamadas con una convención interna estable.
- Sin optimizaciones agresivas en la primera versión.

El backend no debe aceptar IR inválida. Si el verificador detecta un problema,
el error se reporta antes de invocar a Cranelift.

## 8. Runtime y memoria

La estrategia de 0.1 es una arena por proceso. Los detalles están en
[memory-model.md](memory-model.md) y [runtime.md](runtime.md).

Consecuencias:

- Implementación sencilla y segura.
- Sin liberación de memoria hasta el final.
- Sin ciclos en 0.1.
- Posible consumo alto en programas con bucles que crean objetos.

Fases posteriores evaluarán conteo de referencias y recolección de basura.

## 9. Pruebas

### 9.1. Unitarias

Cada crate prueba sus componentes:

- `pyzen-source`: spans, líneas, UTF-8, CRLF.
- `pyzen-diagnostics`: formato, códigos, etiquetas.
- Lexer: cada categoría de token y errores.
- Parser: precedencia, bloques, recuperación.
- Tipos: cada regla positiva y negativa.
- IR: verificador.
- Optimizador: conservación de semántica.
- Backend: generación y ejecución.

### 9.2. Integración

Programas completos compilados y ejecutados. Se comparan salidas y códigos de
salida.

### 9.3. Negativas

Cada código de error tiene al menos un caso que lo provoca y comprueba el span.

### 9.4. Regresión

Cada error corregido se conserva como prueba.

### 9.5. Diferenciales

Cuando exista un subconjunto compatible con Python, se comparan programas
equivalentes. Las diferencias intencionales se documentan.

### 9.6. Rendimiento

Se medirán por separado compilación, ejecución, memoria, tamaño de binarios y
rendimiento del runtime. No se usarán microbenchmarks como única evidencia.

## 10. Dependencias

Política:

- Las crates fundacionales no tienen dependencias externas.
- Cada dependencia nueva debe justificarse.
- Se fijan versiones compatibles.
- Se evitan dependencias abandonadas o innecesarias.
- Cranelift se añadirá en la Fase 7, no antes.
- No se añade un framework de CLI hasta la Fase 10.

## 11. Integración continua

El workflow `.github/workflows/ci.yml` ejecuta:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --workspace
```

La toolchain está fijada en `rust-toolchain.toml`.

## 12. Decisiones arquitectónicas

Las decisiones importantes se registran en [decisions.md](decisions.md). Las
que aún necesitan confirmación están en
[pending-decisions.md](pending-decisions.md).

## 13. Estado actual

Implementado:

- Workspace de Cargo.
- `pyzen-source`.
- `pyzen-diagnostics`.
- Pruebas unitarias y de integración de ambas crates.
- Scripts y CI.

No implementado:

- Lexer.
- Parser y AST.
- Sistema de tipos y análisis semántico.
- IR.
- Backend.
- Runtime y enlazador.
- CLI.
- Biblioteca estándar.
- Módulos.
- Clases.
- Editores.

No se declarará ninguna fase terminada hasta cumplir sus criterios de
aceptación.
