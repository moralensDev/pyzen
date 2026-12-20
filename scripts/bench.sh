#!/usr/bin/env bash
# Phase 14 reproducible performance baseline.
#
# Measures separately: frontend check time, native compile time, executable
# size, program run time and peak memory. Numbers are machine-dependent; use
# them to detect regressions on the same machine, not as absolute claims.
#
# Usage:
#   ./scripts/bench.sh              # print a Markdown report
#   ./scripts/bench.sh --write-doc  # also write docs/performance.md
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

if [[ -d "${HOME}/.cargo/bin" ]]; then
    export PATH="${HOME}/.cargo/bin:${PATH}"
fi

write_doc=0
if [[ "${1:-}" == "--write-doc" ]]; then
    write_doc=1
fi

PYZEN="${repo_root}/target/release/pyzen"
if [[ ! -x "$PYZEN" ]]; then
    echo "compilando el workspace en modo release..." >&2
    cargo build --workspace --release
fi

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

cat > "$tmp/compute.pyzen" <<'EOF'
# Bucle aritmético intensivo: mide el coste del código nativo y del runtime.
def suma(n: int) -> int:
    total: int = 0
    for i in range(n):
        total = total + i
    return total


print(suma(50000000))
EOF

# 1. Tiempo del frontend completo (lexer + parser + tipos) sobre toda la suite válida.
frontend_s=$(
    { /usr/bin/time -f "%e" bash -c 'for f in examples/valid/*.pyzen; do "$0" check "$f" >/dev/null; done' "$PYZEN"; } 2>&1
)

# 2. Tiempo de compilación nativa (-O1) de un programa de un archivo.
compile_s=$(
    { /usr/bin/time -f "%e" "$PYZEN" build "$tmp/compute.pyzen" -o "$tmp/compute" >/dev/null; } 2>&1
)

# 3. Tamaño del ejecutable nativo resultante.
size_bytes=$(stat -c%s "$tmp/compute")
size_human=$(numfmt --to=iec --suffix=B "$size_bytes")

# 4. Tiempo de ejecución y memoria pico (mejor de 3 ejecuciones).
best_run=""
best_rss=0
for _ in 1 2 3; do
    read -r run_s rss_kb < <({ /usr/bin/time -f "%e %M" "$tmp/compute" >/dev/null; } 2>&1)
    if [[ -z "$best_run" ]] || awk "BEGIN {exit !($run_s < $best_run)}"; then
        best_run="$run_s"
    fi
    if [[ "$rss_kb" -gt "$best_rss" ]]; then
        best_rss="$rss_kb"
    fi
done

report=$(cat <<EOF
## Línea base de rendimiento (Fase 14)

| Métrica | Valor |
| --- | --- |
| Frontend \`check\` de 30 programas válidos | ${frontend_s} s |
| Compilación nativa \`-O1\` (programa de bucle) | ${compile_s} s |
| Tamaño del ejecutable nativo | ${size_human} (${size_bytes} bytes) |
| Tiempo de ejecución (50M iteraciones) | ${best_run} s |
| Memoria pico del proceso | ${best_rss} KiB |

- Medido con \`scripts/bench.sh\` sobre la misma máquina; los valores absolutos
  dependen del hardware y de la carga del sistema.
- El tiempo de ejecución y la memoria son el mejor/peor valor de 3 repeticiones.
- No se usa un único microbenchmark como evidencia del rendimiento general del
  lenguaje: sirve para detectar regresiones reproducibles.
EOF
)

echo "$report"
if [[ "$write_doc" -eq 1 ]]; then
    printf '%s\n' "$report" > docs/performance.md
    echo "escrito docs/performance.md" >&2
fi
