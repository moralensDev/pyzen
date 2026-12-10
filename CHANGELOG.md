# Changelog

Todos los cambios relevantes de Pyzen se documentan en este archivo.

El formato sigue [Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/)
y el proyecto utiliza versionado semántico.

## [Unreleased]

### Añadido

- Especificación inicial del lenguaje Pyzen (Fase 0).
- Gramática formal en EBNF con tokens de indentación.
- Documentación del sistema de tipos, modelo de memoria, runtime, diagnósticos,
  compatibilidad con Python y roadmap.
- Catálogo de decisiones de diseño y lista de decisiones pendientes.
- Ejemplos válidos, inválidos y de error en tiempo de ejecución.
- Workspace de Cargo con `pyzen-source` y `pyzen-diagnostics`.
- `pyzen-source`: `SourceFile`, `Span`, `LineIndex` y `LineCol`, con pruebas.
- `pyzen-diagnostics`: modelo de diagnósticos, catálogo de códigos y renderizado
  en terminal, con pruebas.
- Scripts `scripts/build.sh` y `scripts/test.sh`.
- Integración continua con formato, Clippy, pruebas y build.

### Limitaciones conocidas

- No existe lexer, parser, comprobador de tipos, IR, backend ni runtime.
- Los ejemplos describen el lenguaje especificado; aún no son ejecutables.
- Varias decisiones semánticas están marcadas como propuestas en
  `docs/pending-decisions.md`.
