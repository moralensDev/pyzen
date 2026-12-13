# Estrategia Open Source y Difusión Técnica de Alto Nivel

Este documento responde con total honestidad de ingeniería a dos objetivos:

1. **Cómo sacar Pyzen de tu máquina y convertirlo en un proyecto Open Source
   serio** donde cualquiera pueda aportar pero nadie pueda romper las reglas.
2. **Cómo hacer que llegue de verdad —y que se lo tomen en serio— a ingenieros de
   la talla de Guido van Rossum, Microsoft, Google, OpenAI y el equipo de Go.**

---

## 1. Transparencia total: qué puedo hacer yo aquí y qué debes enviar tú

Siguiendo la regla de honestidad del proyecto (`PLAN_MAESTRO.md`: *nunca afirmar
acciones que no se hayan ejecutado realmente*):

- **Lo que NO puedo hacer directamente por ti:** como asistente ejecutándose en
  tu entorno local, no tengo correo personal, cuentas en redes ni canales
  privados para enviar mensajes directos en tu nombre a Guido van Rossum,
  Microsoft, Google, OpenAI o los creadores de Go.
- **Lo que SÍ he dejado listo en tu repositorio:**
  1. Gobernanza estricta (`GOVERNANCE.md`, `CODE_OF_CONDUCT.md`, `SECURITY.md`,
     plantillas obligatorias de PR e Issues en `.github/`) para que ningún
     colaborador externo pueda meter código sin pruebas o saltándose fases.
  2. Un documento técnico ejecutivo en inglés de nivel ingeniería de compiladores
     ([docs/TECHNICAL_OVERVIEW_EN.md](TECHNICAL_OVERVIEW_EN.md)), imprescindible
     para que esos equipos internacionales puedan evaluar Pyzen sin barrera de
     idioma.
  3. Tu sesión de GitHub CLI (`gh`) ya está autenticada en esta máquina como
     `moralensDev`, por lo que publicar el repositorio en GitHub está a un solo
     comando cuando me des luz verde.

---

## 2. La verdad estratégica para que se lo tomen EN SERIO (Timing)

Ingenieros como **Guido van Rossum** (Distinguished Engineer en **Microsoft**,
donde impulsó el proyecto *Faster CPython*), el equipo de **Go en Google** (Rob
Pike, Robert Griesemer, Ian Lance Taylor, Russ Cox) o el equipo de **compiladores
en OpenAI** (creadores de **Triton**, un lenguaje con sintaxis Python compilado a
código nativo de GPU) reciben docenas de proyectos cada semana.

¿Qué separa al 1 % de proyectos que **sí leen, comentan y respetan** del 99 % que
ignoran?

1. **Publicar el repositorio en GitHub YA es positivo** porque muestra un
   historial de Git limpio, fase por fase, con CI en verde y cero humo.
2. **Pero el mensaje directo / presentación pública ("el pitch") debes enviarlo
   justo al completar el Hito C/D (Fases 7, 8, 9 y 10):** es decir, en el
   momento en que alguien en Microsoft, Google u OpenAI pueda clonar el repo,
   ejecutar `pyzen build examples/valid/factorial.pyzen` y ver salir un
   **ejecutable nativo real con Cranelift** que corre sin Python instalado.
   - Si les envías un compilador que ya tiene **especificación formal + tipos
     estrictos + IR verificada + binario nativo real con Cranelift + 0
     dependencias en el frontend**, te ganas respeto técnico inmediato.
   - Si lo envías antes de que genere ejecutables nativos (Fases 7–8), pensarán
     *"otro frontend académico que aún no compila a máquina"*.

---

## 3. Cómo publicar el repositorio en GitHub y blindar las reglas

Con `gh` ya autenticado en tu cuenta `moralensDev`, para publicar el repositorio:

```bash
gh repo create pyzen --public \
  --source=. \
  --remote=origin \
  --description "Statically typed Python-syntax language compiling to standalone native binaries via Rust & Cranelift" \
  --push
```

Una vez creado en GitHub, activa **Branch Protection Rules** en `Settings ->
Branches -> Add branch ruleset` para la rama `main`:

- Marcar **Require a pull request before merging** (nadie empuja directo a `main`
  sin revisión).
- Marcar **Require status checks to pass** seleccionando el job
  `Formato, Clippy, pruebas y build` de `.github/workflows/ci.yml`.
- Marcar **Block force pushes**.

Con eso, **GitHub bloquea automáticamente** cualquier aportación externa que no
pase `rustfmt`, `clippy -D warnings`, todas las pruebas de tipos y el
verificador de IR.

---

## 4. Canales reales para llegar a cada uno de los destinatarios

Los grandes creadores de lenguajes rara vez responden a correos fríos
comerciales, pero **sí leen y participan activamente en foros técnicos públicos
de diseño de lenguajes**:

### A. Guido van Rossum y Microsoft (Python Core / Faster CPython / VS Code)
- **Dónde están realmente:**
  - **Python Discourse (`discuss.python.org`)**, categorías **Ideas** y **Typing**:
    Guido van Rossum y miembros del equipo de Python en Microsoft (Eric Snow,
    Mark Shannon, Brandt Bucher, equipo de Pyright/VS Code) participan allí
    regularmente.
  - **GitHub (`@gvanrossum` / ecosistema `faster-cpython` y `typing-sig`)**:
    valoran enormemente la claridad en el diseño de tipos y la honestidad sobre
    qué subconjunto de Python se compila.
  - **Bytecode Alliance Zulip (`bytecodealliance.zulipchat.com`, canal `#cranelift`)**:
    donde están los ingenieros de compiladores que trabajan con Cranelift (usado
    también en ecosistemas patrocinados por Microsoft, Fastly y Mozilla).

### B. Google y los creadores / equipo de Go (Golang)
- **Por qué Pyzen conecta con la filosofía de Go:** Go fue creado en Google por
  Rob Pike, Ken Thompson y Robert Griesemer con tres obsesiones que **Pyzen
  comparte**:
  1. Compilación nativa ultrarrápida (por eso Pyzen elige **Cranelift** en vez
     del peso de LLVM),
  2. **Cero conversiones numéricas implícitas** (`int` + `float` prohibido en Go
     y prohibido en Pyzen),
  3. Simplicidad ortogonal y dependencias mínimas.
- **Canales reales:**
  - Lista técnica **`golang-nuts`** y comunidades de ingeniería de sistemas/PL
    donde participan ingenieros de compiladores de Google.
  - **Hacker News (`Show HN`)** y **`r/ProgrammingLanguages`**: ingenieros de
    Google (incluidos miembros históricos de Go, V8 y Carbon) leen activamente
    los lanzamientos técnicos de compiladores con benchmarks y diseño limpio en
    la portada de Hacker News.

### C. OpenAI (Equipo de Sistemas y Compiladores / Triton)
- **Por qué les interesa este espacio:** OpenAI desarrolló **Triton**
  (`github.com/triton-lang/triton`), demostrando que la sintaxis de Python con
  compilación nativa estática es clave para software de alto rendimiento e IA.
- **Canales reales:**
  - Comunidad técnica de compiladores (`LLVM / MLIR / Triton` discussions y
    `Show HN` con foco en arquitectura de IR limpia en Rust).

---

## 5. Plantillas en inglés listas para usar (cuando lancemos el primer binario nativo)

### Plantilla 1 — Para Python Discourse (Typing / Language Design) y Guido / Microsoft Python Engineers

> **Subject:** Pyzen: Exploring a strict statically-typed Python subset targeting Cranelift (written in safe Rust)
>
> Hi everyone,
>
> I'm sharing **Pyzen** (`https://github.com/moralensDev/pyzen`), an open-source experiment in designing a strictly typed, ahead-of-time compiled subset of Python syntax that produces standalone native executables via **Cranelift**, with zero dependency on the CPython runtime.
>
> Rather than trying to compile all of dynamic Python, Pyzen takes a specification-first approach inspired by systems languages like Go and Rust:
> - Python function annotations (`def f(x: int) -> int:`) are mandatory compile-time contracts.
> - No implicit numeric promotions (`int + float` is a static error; conversions are explicit), `bool` is distinct from `int`, and conditions require `bool` (no implicit truthiness).
> - Function-wide lexical scoping preserves Python's local-binding rule while statically proving definite assignment—including transitive call-graph verification of module-global reads.
> - The compiler frontend and monomorphic CFG IR verifier (`pyzen-source`, `pyzen-diagnostics`, `pyzen-lexer`, `pyzen-parser`, `pyzen-sema`, `pyzen-ir`) are implemented in Rust with `#![forbid(unsafe_code)]` and zero external crate dependencies.
>
> Every intentional difference from Python is documented upfront in `docs/TECHNICAL_OVERVIEW_EN.md` and `docs/compatibility.md`. Constructive critique on the type rules, scope semantics, and IR design is very welcome.

### Plantilla 2 — Para Hacker News (`Show HN`) / Ingenieros de Go, Google, Microsoft y OpenAI

> **Title:** Show HN: Pyzen – A statically typed Python-syntax compiler in Rust targeting Cranelift
>
> Pyzen (`https://github.com/moralensDev/pyzen`) is an MIT-licensed compiler for a strict, statically typed subset of Python syntax designed for fast native compilation via Cranelift.
>
> Key architectural choices:
> - **Go-like explicitness with Python syntax:** zero implicit `int -> float` conversions, `bool` is not a subtype of `int`, no implicit truthiness, and checked 64-bit integer arithmetic (`E6002` on overflow, zero UB).
> - **Zero-dependency safe Rust frontend + verified IR:** the lexer (with full `INDENT`/`DEDENT` stack), recursive-descent parser, static type/flow checker, and monomorphic basic-block CFG IR (`pyzen-ir` + internal verifier) use `#![forbid(unsafe_code)]` and zero third-party crates.
> - **Spec-first governance:** 90+ conformance cases (positive, negative mapped to stable error codes, and runtime trap specs) gate every commit in CI.
>
> Full English technical overview: `docs/TECHNICAL_OVERVIEW_EN.md`. Feedback from compiler and language designers is deeply appreciated.
