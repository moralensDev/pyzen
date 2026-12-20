//! End-to-end integration tests for Phase 12: multi-module imports, visibility (`_`),
//! cycle detection (`E2010`), local `[dependencies]` (`E2012`), `pyzen.lock`, and
//! incremental build caching (`build/.pyzen-cache`).

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

static TEST_SEQ: AtomicU64 = AtomicU64::new(0);

fn pyzen_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_pyzen"))
}

fn make_workspace(prefix: &str) -> PathBuf {
    let seq = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = env::temp_dir().join(format!(
        "pyzen_phase12_{prefix}_{}_{seq}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("create temp workspace");
    dir
}

fn run_pyzen(cwd: &Path, args: &[&str]) -> Output {
    Command::new(pyzen_bin())
        .args(args)
        .current_dir(cwd)
        .output()
        .expect("spawn pyzen CLI")
}

#[test]
fn multimodule_project_compiles_tests_caches_and_runs_identically_o0_and_o1() {
    let ws = make_workspace("multimod");
    let proj = ws.join("calculadora");
    fs::create_dir_all(proj.join("src/geometria")).expect("create src/geometria");
    fs::create_dir_all(proj.join("tests")).expect("create tests");

    fs::write(
        proj.join("pyzen.toml"),
        concat!(
            "[project]\n",
            "name = \"calculadora\"\n",
            "version = \"0.1.0\"\n",
            "entry = \"src/main.pyzen\"\n",
            "\n",
            "[build]\n",
            "optimization = 1\n",
        ),
    )
    .expect("write pyzen.toml");

    fs::write(
        proj.join("src/texto.pyzen"),
        concat!(
            "_ETIQUETA_INTERNA: str = \"[calc]\"\n",
            "PREFIJO: str = _ETIQUETA_INTERNA + \" \"\n",
            "\n",
            "def formatear(nombre: str, valor: int) -> str:\n",
            "    return PREFIJO + nombre + \"=\" + str(valor)\n",
        ),
    )
    .expect("write src/texto.pyzen");

    fs::write(
        proj.join("src/geometria/circulo.pyzen"),
        concat!(
            "ESCALA: int = 3\n",
            "\n",
            "def _cuadrado(r: int) -> int:\n",
            "    return r * r\n",
            "\n",
            "def area_aprox(radio: int) -> int:\n",
            "    return ESCALA * _cuadrado(radio)\n",
        ),
    )
    .expect("write src/geometria/circulo.pyzen");

    fs::write(
        proj.join("src/main.pyzen"),
        concat!(
            "import geometria.circulo\n",
            "import geometria.circulo as circ\n",
            "from texto import formatear as fmt, PREFIJO\n",
            "\n",
            "a1: int = geometria.circulo.area_aprox(4)\n",
            "a2: int = circ.area_aprox(2) + circ.ESCALA\n",
            "print(fmt(\"a1\", a1))\n",
            "print(PREFIJO + str(a2))\n",
        ),
    )
    .expect("write src/main.pyzen");

    fs::write(
        proj.join("tests/geometria_test.pyzen"),
        concat!(
            "from geometria.circulo import area_aprox\n",
            "from texto import formatear\n",
            "\n",
            "assert_true(area_aprox(5) == 75, \"area_aprox(5) == 75\")\n",
            "assert_true(formatear(\"ok\", 75) == \"[calc] ok=75\", \"formato esperado\")\n",
        ),
    )
    .expect("write tests/geometria_test.pyzen");

    // 1. Project-wide check + single-submodule check inside project.
    let chk = run_pyzen(&proj, &["check"]);
    assert_eq!(
        chk.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&chk.stderr)
    );
    let chk_sub = run_pyzen(&proj, &["check", "src/geometria/circulo.pyzen"]);
    assert_eq!(chk_sub.status.code(), Some(0));

    // 2. `pyzen test` (whole suite and explicit test path) resolves project modules from `src/`.
    let tst = run_pyzen(&proj, &["test"]);
    assert_eq!(
        tst.status.code(),
        Some(0),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&tst.stdout),
        String::from_utf8_lossy(&tst.stderr)
    );
    assert!(String::from_utf8_lossy(&tst.stdout).contains("1 superadas; 0 fallidas"));

    let tst_single = run_pyzen(&proj, &["test", "tests/geometria_test.pyzen"]);
    assert_eq!(tst_single.status.code(), Some(0));

    // 3. Differential execution across `-O0` and `-O1` + incremental build cache verification.
    let expected_stdout = "[calc] a1=48\n[calc] 15\n";

    let run_o0 = run_pyzen(&proj, &["run", "-O0"]);
    assert_eq!(run_o0.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&run_o0.stdout), expected_stdout);

    let bld1 = run_pyzen(&proj, &["build"]);
    assert_eq!(bld1.status.code(), Some(0));
    let bld1_out = String::from_utf8_lossy(&bld1.stdout);
    assert!(
        bld1_out.contains("Compilado: build/"),
        "unexpected first build stdout: {bld1_out}"
    );

    // Immediate second build with unchanged inputs must hit incremental cache!
    let bld2 = run_pyzen(&proj, &["build"]);
    assert_eq!(bld2.status.code(), Some(0));
    let bld2_out = String::from_utf8_lossy(&bld2.stdout);
    assert!(
        bld2_out.contains("Compilado (sin cambios): build/"),
        "expected incremental cache hit, got: {bld2_out}"
    );

    let bin_name = if cfg!(windows) {
        "calculadora.exe"
    } else {
        "calculadora"
    };
    let built_exe = proj.join("build").join(bin_name);
    let direct1 = Command::new(&built_exe)
        .current_dir(&ws)
        .env_clear()
        .output()
        .expect("run standalone binary");
    assert_eq!(direct1.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&direct1.stdout), expected_stdout);

    // Modifying an imported submodule (`src/geometria/circulo.pyzen`) MUST invalidate cache!
    fs::write(
        proj.join("src/geometria/circulo.pyzen"),
        concat!(
            "ESCALA: int = 10\n",
            "\n",
            "def _cuadrado(r: int) -> int:\n",
            "    return r * r\n",
            "\n",
            "def area_aprox(radio: int) -> int:\n",
            "    return ESCALA * _cuadrado(radio)\n",
        ),
    )
    .expect("update src/geometria/circulo.pyzen");

    let bld3 = run_pyzen(&proj, &["build"]);
    assert_eq!(bld3.status.code(), Some(0));
    let bld3_out = String::from_utf8_lossy(&bld3.stdout);
    assert!(
        bld3_out.contains("Compilado: build/"),
        "expected cache invalidation after submodule edit, got: {bld3_out}"
    );

    let direct2 = Command::new(&built_exe)
        .current_dir(&ws)
        .env_clear()
        .output()
        .expect("run updated standalone binary");
    assert_eq!(direct2.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&direct2.stdout),
        "[calc] a1=160\n[calc] 50\n"
    );

    let _ = fs::remove_dir_all(&ws);
}

#[test]
fn local_dependencies_generate_lockfile_isolate_submodules_and_enforce_semver() {
    let ws = make_workspace("local_deps");
    let lib_dir = ws.join("lib_matematicas");
    let app_dir = ws.join("app_principal");
    fs::create_dir_all(lib_dir.join("src")).expect("create lib src");
    fs::create_dir_all(app_dir.join("src")).expect("create app src");

    // `lib_matematicas` has its own `src/constantes.pyzen` AND `src/main.pyzen`.
    fs::write(
        lib_dir.join("pyzen.toml"),
        concat!(
            "[project]\n",
            "name = \"lib_matematicas\"\n",
            "version = \"0.1.0\"\n",
            "entry = \"src/main.pyzen\"\n",
        ),
    )
    .expect("write lib pyzen.toml");

    fs::write(lib_dir.join("src/constantes.pyzen"), "FACTOR: int = 100\n")
        .expect("write lib constantes.pyzen");

    fs::write(
        lib_dir.join("src/main.pyzen"),
        concat!(
            "from constantes import FACTOR\n",
            "\n",
            "def escalar(n: int) -> int:\n",
            "    return n * FACTOR\n",
        ),
    )
    .expect("write lib main.pyzen");

    // `app_principal` ALSO has its own `src/constantes.pyzen` with `FACTOR = 7` to prove
    // package-scoped submodule isolation without symbol collisions!
    fs::write(
        app_dir.join("pyzen.toml"),
        concat!(
            "[project]\n",
            "name = \"app_principal\"\n",
            "version = \"0.1.0\"\n",
            "entry = \"src/main.pyzen\"\n",
            "\n",
            "[dependencies]\n",
            "matematicas = { path = \"../lib_matematicas\", version = \"0.1.0\" }\n",
        ),
    )
    .expect("write app pyzen.toml");

    fs::write(app_dir.join("src/constantes.pyzen"), "FACTOR: int = 7\n")
        .expect("write app constantes.pyzen");

    fs::write(
        app_dir.join("src/main.pyzen"),
        concat!(
            "import matematicas\n",
            "from matematicas.constantes import FACTOR as FACTOR_DEP\n",
            "from constantes import FACTOR as FACTOR_LOCAL\n",
            "\n",
            "total: int = matematicas.escalar(3) + FACTOR_DEP + FACTOR_LOCAL\n",
            "print(total)\n",
        ),
    )
    .expect("write app main.pyzen");

    let ran = run_pyzen(&app_dir, &["run"]);
    assert_eq!(
        ran.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&ran.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&ran.stdout), "407\n");

    // Verify deterministic `pyzen.lock` was generated!
    let lock_path = app_dir.join("pyzen.lock");
    assert!(lock_path.is_file(), "pyzen.lock must be created");
    let lock_text = fs::read_to_string(&lock_path).expect("read pyzen.lock");
    assert!(lock_text.contains("lock_version = 1"));
    assert!(lock_text.contains("name = \"app_principal\""));
    assert!(lock_text.contains("[[package]]"));
    assert!(lock_text.contains("name = \"matematicas\""));
    assert!(lock_text.contains("version = \"0.1.0\""));
    assert!(lock_text.contains("path = \"../lib_matematicas\""));
    assert!(lock_text.contains("checksum = \"fnv1a64:"));

    // Version mismatch (`0.2.0` vs `0.1.0`) MUST fail cleanly with `E2012` (exit 1).
    fs::write(
        app_dir.join("pyzen.toml"),
        concat!(
            "[project]\n",
            "name = \"app_principal\"\n",
            "version = \"0.1.0\"\n",
            "entry = \"src/main.pyzen\"\n",
            "\n",
            "[dependencies]\n",
            "matematicas = { path = \"../lib_matematicas\", version = \"0.2.0\" }\n",
        ),
    )
    .expect("write mismatched app pyzen.toml");

    let bad_ver = run_pyzen(&app_dir, &["check"]);
    assert_eq!(bad_ver.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&bad_ver.stderr).contains("error[E2012]"));

    // Missing local dependency path MUST fail cleanly with `E2012` (exit 1).
    fs::write(
        app_dir.join("pyzen.toml"),
        concat!(
            "[project]\n",
            "name = \"app_principal\"\n",
            "version = \"0.1.0\"\n",
            "entry = \"src/main.pyzen\"\n",
            "\n",
            "[dependencies]\n",
            "matematicas = \"../no_existe_dep\"\n",
        ),
    )
    .expect("write missing dep app pyzen.toml");

    let missing_dep = run_pyzen(&app_dir, &["check"]);
    assert_eq!(missing_dep.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&missing_dep.stderr).contains("error[E2012]"));

    let _ = fs::remove_dir_all(&ws);
}

#[test]
fn diagnostics_report_exact_originating_module_for_compile_and_runtime_errors() {
    let ws = make_workspace("errors");

    // 1. Circular import `ciclo_a -> ciclo_b -> ciclo_a` -> E2010 with cycle chain.
    fs::write(ws.join("ciclo_a.pyzen"), "import ciclo_b\nx: int = 1\n").expect("write ciclo_a");
    fs::write(ws.join("ciclo_b.pyzen"), "import ciclo_a\ny: int = 2\n").expect("write ciclo_b");
    let cyc = run_pyzen(&ws, &["check", "ciclo_a.pyzen"]);
    assert_eq!(cyc.status.code(), Some(1));
    let cyc_err = String::from_utf8_lossy(&cyc.stderr);
    assert!(cyc_err.contains("error[E2010]"), "stderr: {cyc_err}");
    assert!(
        cyc_err.contains("ciclo_a -> ciclo_b -> ciclo_a"),
        "stderr: {cyc_err}"
    );
    assert!(cyc_err.contains("ciclo_b.pyzen"), "stderr: {cyc_err}");

    // 2. Private symbol `_secreto` -> E2011.
    fs::write(
        ws.join("caja.pyzen"),
        "_secreto: int = 99\npublico: int = 1\n",
    )
    .expect("write caja");
    fs::write(
        ws.join("usa_privado.pyzen"),
        "from caja import _secreto\nprint(_secreto)\n",
    )
    .expect("write usa_privado");
    let priv_out = run_pyzen(&ws, &["check", "usa_privado.pyzen"]);
    assert_eq!(priv_out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&priv_out.stderr).contains("error[E2011]"));

    // 3. Duplicate imported binding -> E2002.
    fs::write(
        ws.join("dup_import.pyzen"),
        "from caja import publico\npublico: int = 5\n",
    )
    .expect("write dup_import");
    let dup_out = run_pyzen(&ws, &["check", "dup_import.pyzen"]);
    assert_eq!(dup_out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&dup_out.stderr).contains("error[E2002]"));

    // 4. Missing module -> E2009.
    fs::write(ws.join("falta.pyzen"), "import fantasma.perdido\n").expect("write falta");
    let miss_out = run_pyzen(&ws, &["check", "falta.pyzen"]);
    assert_eq!(miss_out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&miss_out.stderr).contains("error[E2009]"));

    // 5. Type error inside an imported module MUST report the imported module's filename in text & JSON!
    fs::write(
        ws.join("sub_roto.pyzen"),
        "def malo() -> int:\n    return \"no es entero\"\n",
    )
    .expect("write sub_roto");
    fs::write(
        ws.join("entrada_roto.pyzen"),
        "import sub_roto\nprint(sub_roto.malo())\n",
    )
    .expect("write entrada_roto");
    let sub_json = run_pyzen(&ws, &["check", "entrada_roto.pyzen", "--format", "json"]);
    assert_eq!(sub_json.status.code(), Some(1));
    let json_text = String::from_utf8_lossy(&sub_json.stderr);
    assert!(
        json_text.contains("\"code\":\"E0303\""),
        "json: {json_text}"
    );
    assert!(
        json_text.contains("\"file\":\"sub_roto.pyzen\""),
        "expected originating file sub_roto.pyzen, got: {json_text}"
    );

    // 6. Runtime trap (`E6001`) inside an imported module highlights the exact trapping line!
    fs::write(
        ws.join("peligro.pyzen"),
        "def dividir(a: int, b: int) -> int:\n    return a // b\n",
    )
    .expect("write peligro");
    fs::write(
        ws.join("usa_peligro.pyzen"),
        "import peligro\nprint(peligro.dividir(50, 0))\n",
    )
    .expect("write usa_peligro");
    let trap = run_pyzen(&ws, &["run", "usa_peligro.pyzen"]);
    assert_eq!(trap.status.code(), Some(1));
    let trap_err = String::from_utf8_lossy(&trap.stderr);
    assert!(trap_err.contains("error[E6001]"), "stderr: {trap_err}");
    assert!(
        trap_err.contains("return a // b"),
        "expected exact line from imported module, got: {trap_err}"
    );
    assert!(
        trap_err.contains("peligro.pyzen"),
        "expected imported module filename in runtime diagnostic, got: {trap_err}"
    );

    let _ = fs::remove_dir_all(&ws);
}

#[test]
fn repository_multimodule_example_project_passes_test_and_run() {
    let repo_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root")
        .to_path_buf();
    let sample_proj = repo_root.join("examples/projects/calculadora");

    let tst = run_pyzen(&sample_proj, &["test"]);
    assert_eq!(
        tst.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&tst.stderr)
    );
    assert!(String::from_utf8_lossy(&tst.stdout).contains("1 superadas; 0 fallidas"));

    let ran = run_pyzen(&sample_proj, &["run"]);
    assert_eq!(
        ran.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&ran.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&ran.stdout),
        "Radio: 5\nEscala: 3\nArea aproximada: 75\n"
    );
}

#[test]
fn classes_compile_run_and_enforce_visibility_across_modules() {
    let ws = make_workspace("classes");
    fs::write(
        ws.join("modelos.pyzen"),
        concat!(
            "class Usuario:\n",
            "    nombre: str\n",
            "    edad: int\n",
            "\n",
            "    def __init__(self, nombre: str, edad: int) -> None:\n",
            "        self.nombre = nombre\n",
            "        self.edad = edad\n",
            "\n",
            "    def saludar(self) -> str:\n",
            "        return \"Hola \" + self.nombre\n",
            "\n",
            "    def _interno(self) -> int:\n",
            "        return self.edad * 2\n",
            "\n",
            "    def publico(self) -> int:\n",
            "        return self._interno()\n",
            "\n",
            "def crear(nombre: str, edad: int) -> Usuario:\n",
            "    return Usuario(nombre, edad)\n",
        ),
    )
    .expect("write modelos.pyzen");

    fs::write(
        ws.join("main.pyzen"),
        concat!(
            "from modelos import Usuario, crear\n",
            "import modelos\n",
            "\n",
            "u: Usuario = crear(\"Ana\", 30)\n",
            "print(u.saludar())\n",
            "print(u.publico())\n",
            "v: modelos.Usuario = modelos.Usuario(\"Luis\", 40)\n",
            "print(v.edad)\n",
        ),
    )
    .expect("write main.pyzen");

    let ran = run_pyzen(&ws, &["run", "main.pyzen"]);
    assert_eq!(
        ran.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&ran.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&ran.stdout), "Hola Ana\n60\n40\n");

    // Private `_` members stay inaccessible outside their class/module.
    fs::write(
        ws.join("privado.pyzen"),
        concat!(
            "from modelos import Usuario\n",
            "u: Usuario = Usuario(\"Ana\", 30)\n",
            "print(u._interno())\n",
        ),
    )
    .expect("write privado.pyzen");
    let bad = run_pyzen(&ws, &["check", "privado.pyzen"]);
    assert_eq!(bad.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&bad.stderr).contains("E2011"),
        "stderr: {}",
        String::from_utf8_lossy(&bad.stderr)
    );

    let _ = fs::remove_dir_all(&ws);
}
