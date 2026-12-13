# Política de Seguridad / Security Policy

## Alcance de seguridad en Pyzen

Pyzen es un compilador nativo con garantías estrictas de seguridad estática y
ausencia de comportamiento indefinido (*Undefined Behavior*):

1. **Seguridad del compilador frente a entradas maliciosas:** El compilador
   (`pyzen-source`, `pyzen-lexer`, `pyzen-parser`, `pyzen-sema`, `pyzen-ir`)
   está implementado en Rust seguro con `#![forbid(unsafe_code)]`. Ningún
   archivo `.pyzen` malformado debe provocar corrupción de memoria, *panics* no
   controlados ni ejecución arbitraria durante la compilación.
2. **Solidez del sistema de tipos e IR:** Ningún programa con errores de tipos o
   con IR inválida (`E4001`–`E4003`) debe llegar a la generación de código
   máquina.
3. **Frontera del futuro runtime (`Fase 8`):** Cualquier bloque `unsafe`
   necesario para la arena nativa o la ABI de Cranelift deberá estar aislado en
   `pyzen-runtime` / `pyzen-codegen`, documentado con comentarios `// SAFETY:` y
   cubierto por pruebas de límites (`E6001`–`E6005`).

## Qué se considera un fallo de seguridad o solidez (*Soundness Bug*)

- Un archivo `.pyzen` que haga abortar el compilador con un `panic!`.
- Un programa mal tipado que logre pasar `pyzen-sema` y `pyzen-ir::verify_module`
  sin emitir diagnóstico de error.
- En fases con generación nativa (Fases 7–8), cualquier programa Pyzen que
  produzca corrupción de memoria en lugar de un error controlado (`E6001`–`E6005`).

## Cómo reportar una vulnerabilidad

- Para vulnerabilidades críticas (corrupción de memoria o ejecución arbitraria),
  utiliza la pestaña **Security -> Report a vulnerability** (GitHub Private
  Vulnerability Reporting) del repositorio oficial en lugar de abrir un *issue*
  público.
- Para *panics* del frontend o agujeros de tipado sin impacto de explotación,
  abre un reporte con la plantilla de **Bug Report** incluyendo el caso mínimo
  reproducible `.pyzen`.
