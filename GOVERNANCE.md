# Gobernanza y Reglas Innegociables de Ingeniería / Project Governance

Pyzen nace con una regla fundamental: **construir un compilador real, honesto,
verificable y mantenible, sin atajos ni funciones ficticias**. Cualquier persona
o empresa puede contribuir bajo licencia MIT siempre que respete estas reglas.

---

## 1. Reglas técnicas innegociables (Constitución del repositorio)

Todo *Pull Request* —sea de un colaborador externo o de un mantenedor— debe
cumplir sin excepción:

1. **La especificación manda (*Spec-First*):** Ningún cambio semántico entra al
   código sin actualizar primero (o en el mismo PR tras aprobación de diseño)
   [docs/language-spec.md](docs/language-spec.md),
   [docs/grammar.md](docs/grammar.md), [docs/type-system.md](docs/type-system.md)
   y el ADR correspondiente en [docs/decisions.md](docs/decisions.md).
2. **Respeto estricto al orden de fases:** No se saltan fases de
   [docs/roadmap.md](docs/roadmap.md). No se empieza código de una fase cuyos
   prerrequisitos no cumplan sus criterios de aceptación.
3. **Cero *vaporware* / cero *stubs*:** Prohibido crear crates vacías, funciones
   con `todo!()` o implementaciones simuladas que devuelvan éxito falso para
   aparentar soporte de una característica.
4. **Cero ocultamiento de errores:** Prohibido borrar pruebas, relajar lints o
   silenciar diagnósticos para que la integración continua pase en verde.
5. **Política estricta de `unsafe` y `unwrap`:**
   - Todas las crates del compilador puro (`pyzen-source`, `pyzen-diagnostics`,
     `pyzen-lexer`, `pyzen-ast`, `pyzen-parser`, `pyzen-sema`, `pyzen-ir`)
     mantienen `#![forbid(unsafe_code)]`.
   - Prohibido usar `unwrap()` o `expect()` en rutas que procesen archivos de
     entrada no confiables.
   - En futuras fases nativas (`pyzen-runtime`, `pyzen-codegen`), cualquier
     bloque `unsafe` exige justificación arquitectónica y comentario `// SAFETY:`.
6. **Dependencias mínimas:** Las crates del frontend e IR no admiten
   dependencias externas salvo aprobación explícita mediante un ADR.
7. **Puerta de calidad obligatoria:** Todo PR debe pasar `./scripts/test.sh`
   (`cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test --workspace`
   y `cargo build --workspace`) y añadir casos positivos y negativos en
   `examples/` cuando modifique el lenguaje.

---

## 2. Proceso de propuestas de lenguaje (RFC / ADR)

Para proponer una característica nueva o modificar una decisión semántica:

1. Abrir un *issue* con la plantilla **Language / Architecture Proposal**.
2. Especificar impacto en:
   - Gramática EBNF (`docs/grammar.md`),
   - Sistema de tipos (`docs/type-system.md`),
   - Bajada y verificación de IR (`pyzen-ir`),
   - Modelo de memoria y runtime (`docs/memory-model.md`),
   - Diferencias respecto a Python (`docs/compatibility.md`).
3. Una vez aprobada la propuesta por el mantenedor principal, se registra como
   ADR en `docs/decisions.md` y se habilita su implementación en la fase que le
   corresponda.

---

## 3. Roles

- **Autor y Mantenedor Principal (*BDFL / Lead Maintainer*):** define la visión
  del lenguaje, aprueba ADRs/cambios semánticos y vela por que ninguna fase se
  salte ni se degrade la calidad técnica.
- **Revisores (*Reviewers*):** colaboradores con historial demostrado de PRs
  rigurosos que ayudan a auditar solidez de tipos, IR, pruebas y documentación.
- **Colaboradores (*Contributors*):** cualquier persona que aporte código,
  pruebas, casos borde o documentación cumpliendo [CONTRIBUTING.md](CONTRIBUTING.md).
