# Decisiones de diseño

Este documento registra decisiones arquitectónicas y semánticas importantes.
Cada decisión incluye contexto, elección, consecuencias y estado.

Estados:

- **Aceptada:** aplicada en el código o en la especificación de esta entrega.
- **Propuesta:** documentada para revisión; no se implementará sin confirmación
  si afecta a la semántica.
- **Diferida:** se decide en una fase posterior.

---

## ADR-0001 — Workspace de Cargo con crates por responsabilidad

**Estado:** aceptada.

**Contexto:** el plan propone una estructura de crates. No todas las
responsabilidades existen todavía.

**Decisión:** crear un workspace de Cargo y añadir crates solo cuando tengan una
responsabilidad real y pruebas. En esta entrega se crean `pyzen-source` y
`pyzen-diagnostics`.

**Consecuencias:**

- El workspace compila y se prueba desde el primer día.
- No hay crates vacías que aparenten progreso.
- Las crates futuras se añadirán en sus fases.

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

## ADR-0005 — Lints de workspace

**Estado:** aceptada.

**Contexto:** el plan exige buenas prácticas y evitar `unsafe`.

**Decisión:** `unsafe_code = "forbid"`, `missing_docs = "warn"` y
`clippy::all = "warn"`. CI ejecuta Clippy con `-D warnings`.

**Consecuencias:**

- El compilador no puede usar `unsafe`.
- Las APIs públicas deben documentarse.
- CI falla ante avisos de Clippy.

---

## ADR-0006 — Sin conversiones implícitas

**Estado:** propuesta.

**Contexto:** el plan exige conversiones explícitas "cuando corresponda". La
mezcla de `int` y `float` es común en Python, pero `f64` no representa
exactamente todos los `i64`.

**Decisión propuesta:** no hay conversiones implícitas, ni siquiera
`int -> float`. Las operaciones mezcladas son errores de tipos. `/` sobre dos
enteros produce `float` como regla del operador.

**Consecuencias:**

- Mayor explicitud y menos pérdida silenciosa.
- Programas más verbosos: `float(x) + y`.
- La regla puede revisarse si la ergonomía es un problema.

**Pendiente:** confirmar antes de implementar el comprobador de tipos.

---

## ADR-0007 — `bool` es distinto de `int`

**Estado:** propuesta.

**Contexto:** en Python `bool` es subtipo de `int`; `True + 1` es válido.

**Decisión propuesta:** `bool` no participa en aritmética y no se convierte
implícitamente en `int`. Las condiciones deben ser `bool`.

**Consecuencias:**

- Reglas más claras.
- Diferencias con Python documentadas.
- `int(True)` no se admite en 0.1.

---

## ADR-0008 — Enteros de 64 bits con desbordamiento comprobado

**Estado:** propuesta.

**Contexto:** Python usa enteros de precisión arbitraria. Un backend nativo
inicial necesita un tamaño fijo.

**Decisión propuesta:** `int` es `i64`; el desbordamiento en suma, resta,
multiplicación, negación unaria y división entera o resto de `i64::MIN` entre
`-1` termina el proceso con `E6002`. La división por cero también es un error.

**Consecuencias:**

- Implementación directa en Cranelift.
- Diferencia con Python para valores grandes.
- Los enteros grandes se posponen a una fase posterior.

---

## ADR-0009 — Arena por proceso en 0.1

**Estado:** propuesta.

**Contexto:** se necesita una estrategia de memoria concreta para cadenas,
listas y tuplas.

**Decisión propuesta:** asignar objetos en una arena que se libera al terminar
el proceso. No hay liberación individual ni recolector de basura. Si la arena no
puede reservar memoria, el proceso termina con `E6004`.

**Consecuencias:**

- Sencillez y ausencia de errores de liberación.
- Consumo de memoria proporcional a las asignaciones.
- No apto para programas de larga duración.
- La evolución a conteo de referencias o GC se decide con datos.

---

## ADR-0010 — Ámbito de función, no de bloque

**Estado:** propuesta.

**Contexto:** Python usa ámbito de función; otros lenguajes usan ámbito de
bloque.

**Decisión propuesta:** las variables viven en el ámbito de la función
completa. Las variables de módulo no son visibles dentro de funciones.

**Consecuencias:**

- Se acerca a la semántica de Python.
- El análisis de asignación definida debe unir ramas y bucles.
- Las funciones deben recibir los valores globales como parámetros.

---

## ADR-0011 — Sin excepciones de usuario en 0.1

**Estado:** propuesta.

**Contexto:** el plan pide definir el comportamiento de excepciones, pero el
alcance inicial no incluye `try`/`except`.

**Decisión propuesta:** no hay excepciones de usuario. Los errores de runtime
terminan el proceso con un diagnóstico y código 1.

**Consecuencias:**

- Runtime y backend más simples.
- `input` al EOF devuelve `""` en lugar de lanzar `EOFError`.
- Las excepciones se diseñarán en una fase posterior.

---

## ADR-0012 — Un archivo por programa en 0.1

**Estado:** propuesta.

**Contexto:** el sistema de módulos se especifica en la Fase 12.

**Decisión propuesta:** 0.1 compila un único archivo `.pyzen`. `import` está
reservado y produce un error de "no admitido".

**Consecuencias:**

- No hay resolución de módulos ni ciclos.
- La CLI y el proyecto se simplifican.
- Los módulos se añaden después de estabilizar el lenguaje.

---

## ADR-0013 — Referencias hacia adelante entre funciones

**Estado:** propuesta.

**Contexto:** en Python una función debe existir en el momento de la llamada.
En un lenguaje compilado con funciones no first-class, se pueden recolectar
todas las firmas antes de compilar.

**Decisión propuesta:** las funciones del módulo son visibles en todo el
módulo, independientemente del orden de definición.

**Consecuencias:**

- Se permite recursión mutua.
- Difiere de Python si se llama a una función antes de su `def` en el nivel
  superior.
- El compilador puede recolectar firmas en una primera pasada.

---

## ADR-0014 — Diagnósticos en español para 0.1

**Estado:** propuesta.

**Contexto:** la especificación y los ejemplos están en español; el proyecto
podría internacionalizarse.

**Decisión propuesta:** los mensajes de diagnóstico visibles para el usuario
están en español. Los identificadores y el código fuente del compilador están
en inglés. Los códigos son neutrales.

**Consecuencias:**

- Coherencia con la documentación actual.
- La localización se pospone.
- Cambiar a inglés es un cambio de mensajes, no de códigos.

---

## ADR-0015 — Licencia MIT

**Estado:** propuesta.

**Contexto:** el plan exige un archivo `LICENSE` pero no especifica licencia.

**Decisión propuesta:** licencia MIT.

**Consecuencias:**

- Licencia permisiva y sencilla.
- Si se prefiere dual MIT/Apache-2.0, se puede cambiar antes de publicar.
- Los contribuyentes aceptan la licencia del proyecto.

---

## ADR-0016 — Listas inmutables en 0.1

**Estado:** propuesta.

**Contexto:** las listas de Python son mutables, pero la mutación requiere
operaciones de runtime y un modelo de memoria más completo.

**Decisión propuesta:** en 0.1 las listas son inmutables: se crean, se indexan
y se miden, pero no se modifican.

**Consecuencias:**

- No hay `append`, `pop` ni asignación por índice.
- El runtime de listas es más simple.
- La mutabilidad se añadirá con el modelo de memoria definitivo.

---

## ADR-0017 — `range(stop)` únicamente

**Estado:** propuesta.

**Contexto:** Python admite `range(stop)`, `range(start, stop)` y
`range(start, stop, step)`. La sobrecarga complica el sistema de tipos inicial.

**Decisión propuesta:** 0.1 solo admite `range(stop: int) -> range`.

**Consecuencias:**

- Bucles ascendentes desde 0.
- Las otras formas se añadirán como builtins o sobrecargas controladas.
- Los ejemplos usan `range(n)`.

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
