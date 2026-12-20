## Línea base de rendimiento (Fase 14)

| Métrica | Valor |
| --- | --- |
| Frontend `check` de 30 programas válidos | 0.10 s |
| Compilación nativa `-O1` (programa de bucle) | 0.20 s |
| Tamaño del ejecutable nativo | 4,4MB (4530200 bytes) |
| Tiempo de ejecución (50M iteraciones) | 0.23 s |
| Memoria pico del proceso | 2048 KiB |

- Medido con `scripts/bench.sh` sobre la misma máquina; los valores absolutos
  dependen del hardware y de la carga del sistema.
- El tiempo de ejecución y la memoria son el mejor/peor valor de 3 repeticiones.
- No se usa un único microbenchmark como evidencia del rendimiento general del
  lenguaje: sirve para detectar regresiones reproducibles.
