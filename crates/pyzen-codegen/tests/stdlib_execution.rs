//! Phase 11 end-to-end native execution and O0/O1 differential tests for the
//! Pyzen standard library (console, conversions, strings, dynamic lists, tuples,
//! math, assertions/panics, and file I/O).

use std::env;
use std::fs;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use pyzen_codegen::{LinkOptions, OptLevel, compile_source_to_executable_with_opt};
use pyzen_diagnostics::render;
use pyzen_source::SourceFile;

static STDLIB_SEQ: AtomicU64 = AtomicU64::new(0);

fn run_both_o0_and_o1(filename: &str, code: &str, expected_exit: i32) -> Output {
    let out_o0 = compile_and_exec(filename, code, OptLevel::None);
    let out_o1 = compile_and_exec(filename, code, OptLevel::Speed);

    assert_eq!(
        out_o0.status.code(),
        Some(expected_exit),
        "`{filename}` O0 unexpected exit {:?}\nstderr:\n{}",
        out_o0.status.code(),
        String::from_utf8_lossy(&out_o0.stderr)
    );
    assert_eq!(
        out_o1.status.code(),
        Some(expected_exit),
        "`{filename}` O1 unexpected exit {:?}\nstderr:\n{}",
        out_o1.status.code(),
        String::from_utf8_lossy(&out_o1.stderr)
    );
    assert_eq!(
        out_o0.stdout, out_o1.stdout,
        "`{filename}` stdout diverged between O0 and O1"
    );
    assert_eq!(
        out_o0.stderr,
        out_o1.stderr,
        "`{filename}` stderr diverged between O0 and O1\nO0:\n{}\nO1:\n{}",
        String::from_utf8_lossy(&out_o0.stderr),
        String::from_utf8_lossy(&out_o1.stderr)
    );
    out_o1
}

fn compile_and_exec(filename: &str, code: &str, opt: OptLevel) -> Output {
    let seq = STDLIB_SEQ.fetch_add(1, Ordering::Relaxed);
    let run_dir =
        env::temp_dir().join(format!("pyzen_stdlib_{}_{seq}_{opt:?}", std::process::id()));
    fs::create_dir_all(&run_dir).expect("create isolated /tmp dir");

    let exe_name = if cfg!(windows) { "app.exe" } else { "app" };
    let exe_path = run_dir.join(exe_name);
    let source = SourceFile::new(filename, code);

    compile_source_to_executable_with_opt(&source, &exe_path, opt, &LinkOptions::default())
        .unwrap_or_else(|diags| {
            let rendered = diags
                .iter()
                .map(|d| render(d, &source))
                .collect::<Vec<_>>()
                .join("\n");
            panic!("failed to compile `{filename}` at {opt:?}:\n{rendered}");
        });

    let output = Command::new(&exe_path)
        .current_dir(&run_dir)
        .env_clear()
        .output()
        .expect("execute standalone binary");

    let _ = fs::remove_dir_all(&run_dir);
    output
}

#[test]
fn executes_console_conversions_unicode_strings_lists_tuples_and_math_identically_o0_o1() {
    let prog = concat!(
        "# 1. Salida por consola stderr (`eprint`)\n",
        "eprint(\"log-err\")\n",
        "eprint(10)\n",
        "eprint(2.5)\n",
        "eprint(True)\n",
        "\n",
        "# 2. Conversiones y escalares Unicode\n",
        "n: int = parse_int(\"  -1024  \")\n",
        "f: float = parse_float(\" 3.125 \")\n",
        "cp: int = ord(\"ñ\")\n",
        "letra: str = chr(cp)\n",
        "print(n)\n",
        "print(f)\n",
        "print(cp)\n",
        "print(letra)\n",
        "\n",
        "# 3. Cadenas UTF-8\n",
        "limpio: str = str_trim(\"   ¡Hola, Niño!   \")\n",
        "print(str_upper(\"niño\"))\n",
        "print(str_lower(\"NIÑO\"))\n",
        "print(str_starts_with(limpio, \"¡Hola\"))\n",
        "print(str_ends_with(limpio, \"Niño!\"))\n",
        "print(str_contains(limpio, \"Niño\"))\n",
        "print(str_find(limpio, \"Niño\"))\n",
        "print(str_find(limpio, \"zzz\"))\n",
        "print(str_slice(limpio, 1, 5))\n",
        "csv: str = str_replace(\"uno;dos;tres\", \";\", \",\")\n",
        "partes: list[str] = str_split(csv, \",\")\n",
        "print(len(partes))\n",
        "print(str_join(partes, \" | \"))\n",
        "\n",
        "# 4. Listas dinámicas independientes y conversión desde tupla\n",
        "vacia_a: list[int] = []\n",
        "vacia_b: list[int] = []\n",
        "list_push(vacia_a, 77)\n",
        "assert_true(len(vacia_a) == 1 and len(vacia_b) == 0, \"listas vacías independientes\")\n",
        "xs: list[int] = tuple_to_list((10, 20, 30))\n",
        "list_push(xs, 40)\n",
        "sacado: int = list_pop(xs)\n",
        "unida: list[int] = list_concat(xs, [50, 60])\n",
        "recorte: list[int] = list_slice(unida, 1, 4)\n",
        "print(sacado)\n",
        "print(len(recorte))\n",
        "print(sum(recorte))\n",
        "\n",
        "# 5. Matemáticas y utilidades\n",
        "print(abs(-42))\n",
        "print(abs(-3.5))\n",
        "print(min(9, -3))\n",
        "print(max(9, -3))\n",
        "print(min(2.5, 1.25))\n",
        "print(max(2.5, 1.25))\n",
        "print(sum([1.5, 2.25, 0.25]))\n",
        "print(pow_int(3, 5))\n",
        "print(pow_float(2.0, 3.0))\n",
        "print(sqrt(81.0))\n",
        "print(floor(-2.1))\n",
        "print(ceil(-2.9))\n",
        "print(round(2.5))\n",
        "print(round(3.5))\n",
        "print(clamp_int(150, 0, 100))\n",
        "print(clamp_float(-2.0, 0.0, 1.0))\n",
    );

    let out = run_both_o0_and_o1("stdlib_all.pyzen", prog, 0);
    assert_eq!(
        String::from_utf8_lossy(&out.stderr),
        "log-err\n10\n2.5\nTrue\n"
    );
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        concat!(
            "-1024\n",
            "3.125\n",
            "241\n",
            "ñ\n",
            "NIÑO\n",
            "niño\n",
            "True\n",
            "True\n",
            "True\n",
            "7\n",
            "-1\n",
            "Hola\n",
            "3\n",
            "uno | dos | tres\n",
            "40\n",
            "3\n",
            "100\n",
            "42\n",
            "3.5\n",
            "-3\n",
            "9\n",
            "1.25\n",
            "2.5\n",
            "4.0\n",
            "243\n",
            "8.0\n",
            "9.0\n",
            "-3\n",
            "-2\n",
            "2\n",
            "4\n",
            "100\n",
            "0.0\n",
        )
    );
}

#[test]
fn executes_file_io_operations_safely_in_isolated_directory() {
    let prog = concat!(
        "assert_true(not file_exists(\"datos.txt\"), \"no debe existir antes\")\n",
        "write_file(\"datos.txt\", \"Línea 1: niño\\n\")\n",
        "assert_true(file_exists(\"datos.txt\"), \"debe existir tras write_file\")\n",
        "append_file(\"datos.txt\", \"Línea 2: Pyzen\\n\")\n",
        "contenido: str = read_file(\"datos.txt\")\n",
        "lineas: list[str] = str_split(str_trim(contenido), \"\\n\")\n",
        "print(len(lineas))\n",
        "print(lineas[0])\n",
        "print(lineas[1])\n",
    );

    let out = run_both_o0_and_o1("stdlib_fs.pyzen", prog, 0);
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "2\nLínea 1: niño\nLínea 2: Pyzen\n"
    );
}

#[test]
fn stdlib_runtime_traps_report_exact_diagnostic_codes_identically_o0_o1() {
    let cases = [
        (
            "bad_parse_int.pyzen",
            "x: int = parse_int(\"12abc\")\nprint(x)\n",
            "error[E6007]",
        ),
        (
            "bad_parse_float.pyzen",
            "x: float = parse_float(\"no_float\")\nprint(x)\n",
            "error[E6007]",
        ),
        (
            "bad_ord.pyzen",
            "x: int = ord(\"ab\")\nprint(x)\n",
            "error[E6007]",
        ),
        (
            "bad_chr.pyzen",
            "s: str = chr(-5)\nprint(s)\n",
            "error[E6007]",
        ),
        (
            "bad_split.pyzen",
            "xs: list[str] = str_split(\"hola\", \"\")\nprint(len(xs))\n",
            "error[E6007]",
        ),
        (
            "bad_str_slice.pyzen",
            "s: str = str_slice(\"niño\", 0, 10)\nprint(s)\n",
            "error[E6003]",
        ),
        (
            "bad_list_pop.pyzen",
            "xs: list[int] = []\nx: int = list_pop(xs)\nprint(x)\n",
            "error[E6003]",
        ),
        (
            "bad_list_slice.pyzen",
            "xs: list[int] = [1, 2]\nys: list[int] = list_slice(xs, 2, 1)\nprint(len(ys))\n",
            "error[E6003]",
        ),
        (
            "bad_abs_min.pyzen",
            "m: int = -9223372036854775807 - 1\nx: int = abs(m)\nprint(x)\n",
            "error[E6002]",
        ),
        (
            "bad_sum_ovf.pyzen",
            "xs: list[int] = [9223372036854775807, 1]\nx: int = sum(xs)\nprint(x)\n",
            "error[E6002]",
        ),
        (
            "bad_pow_neg.pyzen",
            "x: int = pow_int(2, -3)\nprint(x)\n",
            "error[E6007]",
        ),
        (
            "bad_pow_ovf.pyzen",
            "x: int = pow_int(100000, 10)\nprint(x)\n",
            "error[E6002]",
        ),
        (
            "bad_sqrt.pyzen",
            "x: float = sqrt(-4.0)\nprint(x)\n",
            "error[E6007]",
        ),
        (
            "bad_clamp.pyzen",
            "x: int = clamp_int(5, 10, 0)\nprint(x)\n",
            "error[E6007]",
        ),
        (
            "bad_assert.pyzen",
            "assert_true(2 + 2 == 5, \"matemática rota\")\n",
            "error[E6006]",
        ),
        (
            "bad_panic.pyzen",
            "panic(\"fallo deliberado\")\n",
            "error[E6006]",
        ),
        (
            "bad_read_file.pyzen",
            "s: str = read_file(\"archivo_que_no_existe.txt\")\nprint(s)\n",
            "error[E6005]",
        ),
    ];

    for (name, code, expected_diag) in cases {
        let out = run_both_o0_and_o1(name, code, 1);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            stderr.contains(expected_diag),
            "expected `{expected_diag}` in `{name}`, got:\n{stderr}"
        );
        assert!(
            stderr.contains(&format!("--> {name}:")),
            "missing exact location `--> {name}:` in:\n{stderr}"
        );
    }
}
