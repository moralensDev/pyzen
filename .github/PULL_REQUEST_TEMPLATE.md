## Resumen / Summary

<!-- Describe qué hace este PR y a qué Fase de docs/roadmap.md pertenece. -->
- **Fase objetivo (`docs/roadmap.md`):** Fase ___
- **ADRs / Documentos relacionados:** ___

## Qué cambia / Changes

- 

## Lista de verificación obligatoria / Mandatory Quality Checklist

Marca cada punto únicamente después de haberlo verificado realmente:

- [ ] Este PR respeta el orden de fases de `docs/roadmap.md` y **no** introduce crates vacías ni funciones ficticias (*stubs* / `todo!()`).
- [ ] Si cambia la sintaxis o semántica, se actualizaron `docs/language-spec.md`, `docs/grammar.md`, `docs/type-system.md`, `docs/compatibility.md` y `docs/decisions.md`.
- [ ] No se añadió `unsafe` en ninguna crate del frontend/IR (`#![forbid(unsafe_code)]`), ni `unwrap()`/`expect()` sobre entradas de usuario.
- [ ] No se añadieron dependencias externas no aprobadas mediante ADR.
- [ ] Se añadieron pruebas unitarias y, si aplica, casos positivos (`examples/valid/`) y negativos (`examples/invalid/` + `cases.toml`).
- [ ] Ejecuté `./scripts/test.sh` localmente (`fmt`, `clippy -D warnings`, `test`, `build`) con 0 errores y 0 avisos.
- [ ] Actualicé `CHANGELOG.md`.

## Comandos ejecutados y salida verificable / Verification Output

```text
$ ./scripts/test.sh
(pega aquí el resumen real de ejecución)
```
