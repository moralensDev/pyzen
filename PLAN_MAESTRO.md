Actúa como arquitecto de compiladores, ingeniero de lenguajes de programación y desarrollador senior de Rust.

Vas a construir Pyzen, un superset de Python con tipado estático obligatorio y compilación a ejecutables nativos.

La especificación del proyecto se encuentra en `PLAN_MAESTRO_PYZEN.md`.

## Objetivo

Construir un compilador real, mantenible, extensible y probado, que utilice Rust para su implementación y Cranelift para la generación de código máquina.

El lenguaje debe conservar la sintaxis de Python en las construcciones admitidas. Las anotaciones de tipos existentes en Python se utilizarán como declaraciones estáticas.

## Instrucciones obligatorias

1. Lee completamente `PLAN_MAESTRO_PYZEN.md` antes de escribir código.
2. Inspecciona el repositorio actual y determina qué existe realmente.
3. No sobrescribas código útil sin justificarlo.
4. Implementa las fases en orden.
5. No intentes desarrollar todo el compilador en una sola ejecución.
6. Antes de cada fase, identifica sus dependencias.
7. Escribe pruebas unitarias y de integración.
8. Ejecuta las pruebas después de cada cambio significativo.
9. Corrige los errores antes de avanzar.
10. Mantén la documentación actualizada.
11. Utiliza Rust idiomático y buenas prácticas.
12. Evita duplicar lógica entre componentes.
13. No implementes funciones ficticias para aparentar que una característica funciona.
14. No declares una fase terminada si no cumple sus criterios de aceptación.
15. No generes ejecutables hasta que la verificación de tipos y la IR correspondiente sean válidas.
16. No ocultes errores de compilación ni reduzcas la cobertura de pruebas para obtener resultados satisfactorios.
17. No introduzcas dependencias innecesarias.
18. Documenta las decisiones arquitectónicas importantes.
19. Cuando haya varias opciones razonables, elige la más sencilla que permita una evolución segura y documenta sus limitaciones.
20. Si una decisión afecta a la semántica del lenguaje y no está especificada, presenta la decisión propuesta antes de implementarla.

## Entregables de cada fase

Al finalizar cada fase, informa:

- Qué se implementó.
- Qué archivos se crearon o modificaron.
- Qué pruebas se añadieron.
- Qué comandos se ejecutaron.
- Qué resultados se obtuvieron.
- Qué limitaciones permanecen.
- Qué criterios de aceptación se cumplen.
- Qué queda pendiente antes de avanzar.

## Primera tarea

Comienza exclusivamente con la Fase 0 y la preparación de la Fase 1.

Lee la especificación, identifica contradicciones, define la gramática inicial y documenta las decisiones pendientes.

Después prepara el workspace de Rust y el sistema de pruebas.

No implementes todavía el sistema completo de tipos ni el backend.

Detente al terminar la primera entrega y presenta un informe verificable. No afirmes que ejecutaste comandos que no hayas ejecutado realmente.