# Pyzen — Technical Architecture & Language Overview (English)

**Specification Version:** `0.1`  
**Compiler Implementation:** Rust (2024 Edition, `#![forbid(unsafe_code)]` across all compiler crates, zero external dependencies in frontend & IR)  
**Target Native Backend:** Cranelift (`x86-64` Linux primary target; Windows `x86-64` and macOS `ARM64` planned)  
**License:** MIT

---

## 1. Motivation & Design Philosophy

Pyzen is a statically typed, ahead-of-time (AOT) compiled programming language that preserves **clean, recognizable Python syntax** while enforcing **sound static typing, explicit semantics, and standalone native binary compilation without a Python runtime or CPython C-API dependency**.

Pyzen draws deliberate inspiration from two traditions:

1. **Python's readability:** indentation-structured blocks, familiar `def f(x: int) -> int:` type annotations treated as compile-time contracts rather than optional hints, and minimal syntactic noise.
2. **Systems/Go-like engineering discipline:** fast compilation (targeting Cranelift rather than multi-million-line LLVM pipelines), zero implicit numeric conversions (`int + float` is a static error; `float(x) + y` is required), `bool` strictly distinct from `int`, no implicit truthiness, deterministic error codes, and zero undefined behavior.

### Honest Positioning in the Python Compiler Landscape

| Project | Approach | Dependency on CPython | Static Soundness |
| --- | --- | --- | --- |
| **CPython / Faster CPython** | Dynamic bytecode VM + Tier-2 JIT | Full CPython runtime | Dynamic |
| **mypyc / Cython** | Compiles typed Python to CPython C extensions | Requires CPython runtime & `PyObject*` | Partial / gradual |
| **Codon** | Ahead-of-time Python-like compiler via LLVM | Standalone native | Static + type inference (LLVM compile cost) |
| **Mojo** | Pythonic systems superset with ownership/lifetimes | Standalone native (closed/evolving stdlib) | Static + ownership model |
| **Pyzen** | Strictly typed Python subset -> verified monomorphic CFG IR -> Cranelift | **Zero Python runtime dependency** | **Strict nominal/structural equality, no implicit coercions, no UB** |

Pyzen explicitly documents itself as a **statically typed subset of Python syntax**, not a drop-in CPython replacement. Every intentional semantic departure from Python is cataloged and tested.

---

## 2. Current Implementation Status (Strict No-Vaporware Policy)

Pyzen enforces a strict engineering rule ([GOVERNANCE.md](../GOVERNANCE.md)): **no empty crates, no `todo!()` stubs, and no feature claims without end-to-end automated tests.**

### Implemented and Verified Today (Phases 0 through 12 — Optimizing AOT Compiler, `pyzen` CLI, Native Standard Library & Multi-Module Projects)

| Crate | Phase | Responsibility | External Dependencies |
| --- | --- | --- | --- |
| `pyzen-source` | Phase 1 | UTF-8 `SourceFile`, byte `Span`, `LineIndex` (`LF`/`CRLF`, Unicode scalar columns) | `0` |
| `pyzen-diagnostics` | Phase 2 | Stable error catalog (`E0xxx`–`E7xxx`, `W2xxx`), `rustc`-style terminal renderer, optional ANSI colors, RFC 8259 JSON output for IDEs/LSP | `0` |
| `pyzen-lexer` | Phase 3 | Full UTF-8 scanner, `INDENT`/`DEDENT` stack, implicit continuation inside `()`/`[]`, `i64`/`f64`/string literal validation | `0` |
| `pyzen-ast` | Phase 4 | Immutable typed AST nodes carrying exact byte `Span`s and error recovery sentinels | `0` |
| `pyzen-parser` | Phase 4 | Recursive-descent parser, full operator precedence, indexed mutation `xs[i] = v`, dedicated diagnostics for excluded Python constructs (`E1007`), statement/block error recovery | `0` |
| `pyzen-sema` | Phases 5 & 12 | Static type system, deterministic multi-module DAG resolver (`import` / `from ... import ...`), cycle detection (`E2010`), `_` private symbol visibility (`E2011`), forward function references, safe module-global reads (`E2003`), bidirectional `[]` inference, conservative return-path analysis (`E2007`) | `0` |
| `pyzen-ir` | Phases 6 & 9 | Monomorphic basic-block CFG IR, lowering of short-circuit `and`/`or` and `while`/`for` loops, conservative IR optimizer (`OptLevel::None` / `OptLevel::Speed`: trap-aware constant folding, propagation, algebraic identities, local CSE, branch/block simplification, pure DCE), deterministic printer, and IR verifier (`E4001`–`E4003`) | `0` |
| `pyzen-codegen` | Phases 7–9 | Cranelift (`0.121.2`) native machine-code backend (`#![forbid(unsafe_code)]`) with configurable `O0`/`O1` codegen emitting `.o` object files for the entire Pyzen `0.1` language and linking standalone native executables (`E5001`–`E5003`) | `cranelift-*`, `target-lexicon` |
| `pyzen-runtime` | Phases 8 & 11 | Static native runtime (`libpyzen_runtime.a`): safe 64-bit handle arena (`E6004` OOM checks), full typed standard library (UTF-8 strings, dynamic lists, tuples, `range`, math, `parse_int`/`parse_float` `E6007`, `assert_true`/`panic` `E6006`, console & file I/O `E6005`), and embedded-source diagnostic rendering (`E6001`–`E6007`) | `0` |
| `pyzen-cli` | Phases 10 & 12 | User-facing `pyzen` terminal CLI (`--version`, `check`, `build`, `run`, `new`, `test`, `clean`, `doctor`), `pyzen.toml` manifest with SemVer-validated local `[dependencies]` (`E2012`), deterministic `pyzen.lock`, `build/.pyzen-cache` incremental builds, `-O0`/`-O1`, `--emit-ir`, `--emit-obj`, and text/ANSI/JSON diagnostic output (`0`/`1`/`2` exit codes) | `0` |

### Next Phases in Strict Order (Milestone E — Product)

- **Phases 13–18:** Classes & OOP (Phase 13), fuzzing & stability suite (Phase 14), VS Code / LSP & PyCharm integrations (Phases 15–16), cross-platform packaging & final docs (Phases 17–18).

---

## 3. Highlights of Technical Rigor

### 3.1. Sound Module-Global Reads Without `UnboundLocal` Surprises
Functions in Pyzen `0.1` use Python's function-wide lexical scope: assigning `x = ...` anywhere in a function makes `x` local throughout the entire function body (reading `x` prior to local assignment is caught statically as `E2003`). Unshadowed names resolve to module-level globals, and `pyzen-sema` computes **transitive global reads across the call graph** to prove at compile time that no top-level call can read a global variable before its definite assignment.

### 3.2. Block-Local Single-Assignment Temporaries + Verified CFG IR (`pyzen-ir`)
`pyzen-ir` lowers high-level control flow (`if`/`elif`/`else`, `while`, `for` over `range(start, stop, step)`, `list[T]`, and homogeneous `tuple[...]`, plus short-circuiting `and`/`or`) into explicit basic blocks (`bb0`, `bb1`, ...) with monomorphic instructions (`add.int`, `div.int_to_float`, `concat.str`, `list_get`, `list_set`, `tuple_get`) and three terminators (`jmp`, `br`, `ret`).

Every `IrModule` must pass `pyzen_ir::verify_module` before codegen, checking:
- Block-local single-assignment and definition-before-use for every `%temp`,
- Exact monomorphic operand/result types on all instructions and terminators,
- Bounds of all `BlockId`, `LocalId`, `GlobalId`, `FuncId`, and static tuple fields.

Example textual IR emitted for a recursive factorial function:

```text
func fn1 @factorial($l0(n): int) -> int {
  bb0:
    %0: int = load_local $l0
    %1: int = const.int 1
    %2: bool = cmp.le.int %0, %1
    br %2, bb1, bb2
  bb1:
    %3: int = const.int 1
    ret %3
  bb2:
    %4: int = load_local $l0
    %5: int = load_local $l0
    %6: int = const.int 1
    %7: int = sub.int %5, %6
    %8: int = call fn1(%7)
    %9: int = mul.int %4, %8
    ret %9
}
```

---

## 4. Reproducible Verification

Requires Rust (`rustup` reads `rust-toolchain.toml` automatically):

```bash
./scripts/test.sh
```

This single script runs:
1. `cargo fmt --all -- --check`
2. `cargo clippy --workspace --all-targets -- -D warnings`
3. `cargo test --workspace` (unit tests, integration tests, multi-module & local-dependency end-to-end project tests, conformance harness across 28 valid programs, 65 negative cases in `examples/invalid/cases.toml`, and full IR lowering + verification)
4. `cargo build --workspace`
