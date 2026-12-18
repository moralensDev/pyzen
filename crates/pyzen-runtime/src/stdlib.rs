//! Safe Rust implementations of Phase 11 standard-library runtime operations.
//!
//! Enforces `#![forbid(unsafe_code)]`; `lib.rs` exposes thin `extern "C"` wrappers
//! delegating directly to these functions.

#![forbid(unsafe_code)]

use std::fs::{self, OpenOptions};
use std::io::{self, Write as _};
use std::path::Path;

use pyzen_diagnostics::codes;

use crate::arena::{IndexBoundsError, with_state, with_state_mut};
use crate::format::{format_bool, format_float};
use crate::trap::abort_with_diagnostic;

/// Writes `value` followed by `\n` to `stderr`.
pub fn eprint_int(value: i64) {
    let mut err = io::stderr().lock();
    let _ = writeln!(err, "{value}");
}

/// Writes formatted `f64` followed by `\n` to `stderr`.
pub fn eprint_float(value: f64) {
    let text = format_float(value);
    let mut err = io::stderr().lock();
    let _ = writeln!(err, "{text}");
}

/// Writes `True` / `False` followed by `\n` to `stderr`.
pub fn eprint_bool(value: u8) {
    let mut err = io::stderr().lock();
    let _ = writeln!(err, "{}", format_bool(value));
}

/// Writes arena string `handle` followed by `\n` to `stderr`.
pub fn eprint_str(handle: u64) {
    with_state(|state| {
        let text = state.get_str(handle);
        let mut err = io::stderr().lock();
        let _ = writeln!(err, "{text}");
    });
}

/// Parses a trimmed decimal `i64` from `handle`, aborting with `E6007` on failure.
pub fn parse_int(handle: u64, byte_start: u32, byte_end: u32) -> i64 {
    let parsed = with_state(|state| {
        let raw = state.get_str(handle);
        raw.trim().parse::<i64>().map_err(|_| raw.to_owned())
    });
    match parsed {
        Ok(v) => v,
        Err(bad) => abort_with_diagnostic(
            codes::E6007_VALUE_ERROR,
            &format!("no se pudo convertir `{bad}` a `int` de 64 bits"),
            "formato entero inválido o fuera de rango en `parse_int`",
            byte_start,
            byte_end,
        ),
    }
}

/// Parses a trimmed IEEE-754 `f64` from `handle`, aborting with `E6007` on failure.
pub fn parse_float(handle: u64, byte_start: u32, byte_end: u32) -> f64 {
    let parsed = with_state(|state| {
        let raw = state.get_str(handle);
        raw.trim().parse::<f64>().map_err(|_| raw.to_owned())
    });
    match parsed {
        Ok(v) => v,
        Err(bad) => abort_with_diagnostic(
            codes::E6007_VALUE_ERROR,
            &format!("no se pudo convertir `{bad}` a `float`"),
            "formato numérico inválido en `parse_float`",
            byte_start,
            byte_end,
        ),
    }
}

/// Returns the Unicode scalar code point of a 1-character string (`E6007` if `len != 1`).
pub fn ord(handle: u64, byte_start: u32, byte_end: u32) -> i64 {
    let res = with_state(|state| {
        let s = state.get_str(handle);
        let mut chars = s.chars();
        match (chars.next(), chars.next()) {
            (Some(ch), None) => Ok(i64::from(u32::from(ch))),
            _ => Err(s.chars().count()),
        }
    });
    match res {
        Ok(code) => code,
        Err(actual_len) => abort_with_diagnostic(
            codes::E6007_VALUE_ERROR,
            &format!("`ord` espera una cadena de longitud 1, pero recibió longitud {actual_len}"),
            "se requiere exactamente un carácter Unicode",
            byte_start,
            byte_end,
        ),
    }
}

/// Converts a valid Unicode scalar value to a 1-character arena string (`E6007` on invalid code).
pub fn chr(code: i64, byte_start: u32, byte_end: u32) -> u64 {
    let Some(ch) = u32::try_from(code).ok().and_then(char::from_u32) else {
        abort_with_diagnostic(
            codes::E6007_VALUE_ERROR,
            &format!("punto de código Unicode inválido `{code}` en `chr`"),
            "el valor debe ser un escalar Unicode válido (`0..=0x10FFFF`, no subrogado)",
            byte_start,
            byte_end,
        );
    };
    let mut s = String::with_capacity(4);
    s.push(ch);
    alloc_str_or_oom(s, byte_start, byte_end)
}

/// Trims leading and trailing Unicode whitespace from `handle`.
pub fn str_trim(handle: u64, byte_start: u32, byte_end: u32) -> u64 {
    let out = with_state(|state| state.get_str(handle).trim().to_owned());
    alloc_str_or_oom(out, byte_start, byte_end)
}

/// Converts `handle` to Unicode uppercase.
pub fn str_upper(handle: u64, byte_start: u32, byte_end: u32) -> u64 {
    let out = with_state(|state| state.get_str(handle).to_uppercase());
    alloc_str_or_oom(out, byte_start, byte_end)
}

/// Converts `handle` to Unicode lowercase.
pub fn str_lower(handle: u64, byte_start: u32, byte_end: u32) -> u64 {
    let out = with_state(|state| state.get_str(handle).to_lowercase());
    alloc_str_or_oom(out, byte_start, byte_end)
}

/// Returns `1` if `s` starts with `prefix`, `0` otherwise.
#[must_use]
pub fn str_starts_with(s: u64, prefix: u64) -> u8 {
    with_state(|state| u8::from(state.get_str(s).starts_with(state.get_str(prefix))))
}

/// Returns `1` if `s` ends with `suffix`, `0` otherwise.
#[must_use]
pub fn str_ends_with(s: u64, suffix: u64) -> u8 {
    with_state(|state| u8::from(state.get_str(s).ends_with(state.get_str(suffix))))
}

/// Returns `1` if `s` contains `sub`, `0` otherwise.
#[must_use]
pub fn str_contains(s: u64, sub: u64) -> u8 {
    with_state(|state| u8::from(state.get_str(s).contains(state.get_str(sub))))
}

/// Returns the 0-based Unicode scalar index of the first occurrence of `sub` in `s`, or `-1`.
#[must_use]
pub fn str_find(s: u64, sub: u64) -> i64 {
    with_state(|state| {
        let hay = state.get_str(s);
        let needle = state.get_str(sub);
        match hay.find(needle) {
            Some(byte_idx) => i64::try_from(hay[..byte_idx].chars().count()).unwrap_or(-1),
            None => -1,
        }
    })
}

/// Replaces all occurrences of `old` with `new` in `s`.
pub fn str_replace(s: u64, old: u64, new: u64, byte_start: u32, byte_end: u32) -> u64 {
    let replaced = with_state(|state| {
        state
            .get_str(s)
            .replace(state.get_str(old), state.get_str(new))
    });
    alloc_str_or_oom(replaced, byte_start, byte_end)
}

/// Extracts Unicode scalar slice `s[start..end]` (`E6003` if out of bounds).
pub fn str_slice(s: u64, start: i64, end: i64, byte_start: u32, byte_end: u32) -> u64 {
    let res = with_state(|state| {
        let char_len = state.str_char_len(s);
        if start < 0 || end < start || end > char_len {
            return Err(char_len);
        }
        let s_idx = usize::try_from(start).unwrap_or(0);
        let take_n = usize::try_from(end - start).unwrap_or(0);
        let sub: String = state.get_str(s).chars().skip(s_idx).take(take_n).collect();
        Ok(sub)
    });
    match res {
        Ok(sub) => alloc_str_or_oom(sub, byte_start, byte_end),
        Err(len) => abort_with_diagnostic(
            codes::E6003_INDEX_OUT_OF_BOUNDS,
            &format!("rango `[{start}..{end}]` fuera de límites en `str_slice` (longitud {len})"),
            "se requiere `0 <= inicio <= fin <= len(s)`",
            byte_start,
            byte_end,
        ),
    }
}

/// Splits `s` by non-empty `sep` into a new `list[str]` (`E6007` if `sep == ""`).
pub fn str_split(s: u64, sep: u64, byte_start: u32, byte_end: u32) -> u64 {
    let parts: Result<Vec<String>, ()> = with_state(|state| {
        let delim = state.get_str(sep);
        if delim.is_empty() {
            return Err(());
        }
        Ok(state.get_str(s).split(delim).map(str::to_owned).collect())
    });

    let Ok(items) = parts else {
        abort_with_diagnostic(
            codes::E6007_VALUE_ERROR,
            "el separador de `str_split` no puede ser una cadena vacía",
            "proporciona un separador no vacío",
            byte_start,
            byte_end,
        );
    };

    let handle_opt = with_state_mut(|state| {
        let mut handles = Vec::new();
        handles.try_reserve_exact(items.len()).ok()?;
        for item in items {
            let h = state.alloc_owned_string(item)?;
            handles.push(h);
        }
        state.alloc_list_from_vec(handles)
    });

    handle_opt.unwrap_or_else(|| abort_oom(byte_start, byte_end))
}

/// Joins `parts: list[str]` using `sep: str` into a new arena string.
pub fn str_join(list_handle: u64, sep_handle: u64, byte_start: u32, byte_end: u32) -> u64 {
    let joined = with_state(|state| {
        let slots = state.list_slots_clone(list_handle);
        if slots.is_empty() {
            return String::new();
        }
        let sep = state.get_str(sep_handle);
        let mut out = String::new();
        for (idx, h) in slots.iter().enumerate() {
            if idx > 0 {
                out.push_str(sep);
            }
            out.push_str(state.get_str(*h));
        }
        out
    });
    alloc_str_or_oom(joined, byte_start, byte_end)
}

/// Appends `bits` to `list_handle` (`E6004` on OOM).
pub fn list_push(list_handle: u64, bits: u64, byte_start: u32, byte_end: u32) {
    if with_state_mut(|state| state.list_push(list_handle, bits)).is_none() {
        abort_oom(byte_start, byte_end);
    }
}

/// Pops and returns the last element of `list_handle` (`E6003` if empty).
pub fn list_pop(list_handle: u64, byte_start: u32, byte_end: u32) -> u64 {
    match with_state_mut(|state| state.list_pop(list_handle)) {
        Ok(bits) => bits,
        Err(IndexBoundsError) => abort_with_diagnostic(
            codes::E6003_INDEX_OUT_OF_BOUNDS,
            "no se puede ejecutar `list_pop` sobre una lista vacía",
            "la lista tiene longitud 0",
            byte_start,
            byte_end,
        ),
    }
}

/// Concatenates two homogeneous lists into a newly allocated list (`E6004` on OOM).
pub fn list_concat(a: u64, b: u64, byte_start: u32, byte_end: u32) -> u64 {
    with_state_mut(|state| state.list_concat(a, b))
        .unwrap_or_else(|| abort_oom(byte_start, byte_end))
}

/// Extracts sub-list `xs[start..end]` (`E6003` on out-of-bounds, `E6004` on OOM).
pub fn list_slice(handle: u64, start: i64, end: i64, byte_start: u32, byte_end: u32) -> u64 {
    let res =
        with_state_mut(|state| (state.list_slice(handle, start, end), state.list_len(handle)));
    match res {
        (Ok(Some(h)), _) => h,
        (Ok(None), _) => abort_oom(byte_start, byte_end),
        (Err(IndexBoundsError), len) => abort_with_diagnostic(
            codes::E6003_INDEX_OUT_OF_BOUNDS,
            &format!("rango `[{start}..{end}]` fuera de límites en `list_slice` (longitud {len})"),
            "se requiere `0 <= inicio <= fin <= len(xs)`",
            byte_start,
            byte_end,
        ),
    }
}

/// Copies a homogeneous tuple into a newly allocated mutable list (`E6004` on OOM).
pub fn tuple_to_list(tuple_handle: u64, byte_start: u32, byte_end: u32) -> u64 {
    with_state_mut(|state| state.tuple_to_list(tuple_handle))
        .unwrap_or_else(|| abort_oom(byte_start, byte_end))
}

/// Checked 64-bit integer absolute value (`E6002` on `i64::MIN`).
pub fn abs_int(x: i64, byte_start: u32, byte_end: u32) -> i64 {
    x.checked_abs().unwrap_or_else(|| {
        abort_with_diagnostic(
            codes::E6002_INTEGER_OVERFLOW,
            "desbordamiento en `abs(int)` sobre `i64::MIN`",
            "el valor absoluto excede `i64::MAX`",
            byte_start,
            byte_end,
        )
    })
}

/// Minimum of two `f64` values propagating `NaN` according to IEEE-754.
#[must_use]
pub fn min_float(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a < b || (a == b && a.is_sign_negative()) {
        a
    } else {
        b
    }
}

/// Maximum of two `f64` values propagating `NaN` according to IEEE-754.
#[must_use]
pub fn max_float(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a > b || (a == b && a.is_sign_positive()) {
        a
    } else {
        b
    }
}

/// Checked sum over `list[int]` (`E6002` on signed 64-bit overflow).
pub fn sum_int(list_handle: u64, byte_start: u32, byte_end: u32) -> i64 {
    let slots = with_state(|state| state.list_slots_clone(list_handle));
    let mut acc: i64 = 0;
    for bits in slots {
        #[allow(clippy::cast_possible_wrap)]
        let item = bits as i64;
        acc = acc.checked_add(item).unwrap_or_else(|| {
            abort_with_diagnostic(
                codes::E6002_INTEGER_OVERFLOW,
                "desbordamiento de `int` (`i64`) al sumar elementos en `sum`",
                "la suma acumulada excede el rango de 64 bits",
                byte_start,
                byte_end,
            )
        });
    }
    acc
}

/// IEEE-754 sum over `list[float]`.
#[must_use]
pub fn sum_float(list_handle: u64) -> f64 {
    let slots = with_state(|state| state.list_slots_clone(list_handle));
    let mut acc: f64 = 0.0;
    for bits in slots {
        acc += f64::from_bits(bits);
    }
    acc
}

/// Checked integer exponentiation (`E6007` if `exp < 0`, `E6002` on overflow).
pub fn pow_int(base: i64, exp: i64, byte_start: u32, byte_end: u32) -> i64 {
    let Ok(mut e) = u32::try_from(exp) else {
        if exp < 0 {
            abort_with_diagnostic(
                codes::E6007_VALUE_ERROR,
                &format!("`pow_int` no admite exponentes negativos (`{exp}`)"),
                "usa `pow_float(float(base), float(exp))` para potencias con exponente negativo",
                byte_start,
                byte_end,
            );
        }
        // `exp > u32::MAX`: only `-1`, `0`, and `1` do not overflow `i64`!
        return match base {
            0 => 0,
            1 => 1,
            -1 => {
                if exp % 2 == 0 {
                    1
                } else {
                    -1
                }
            }
            _ => abort_overflow("desbordamiento en `pow_int`", byte_start, byte_end),
        };
    };

    let mut result: i64 = 1;
    let mut cur: i64 = base;
    while e > 0 {
        if e & 1 == 1 {
            result = result.checked_mul(cur).unwrap_or_else(|| {
                abort_overflow("desbordamiento en `pow_int`", byte_start, byte_end)
            });
        }
        e >>= 1;
        if e > 0 {
            cur = cur.checked_mul(cur).unwrap_or_else(|| {
                abort_overflow("desbordamiento en `pow_int`", byte_start, byte_end)
            });
        }
    }
    result
}

/// Floating-point exponentiation `base ** exp`.
#[must_use]
pub fn pow_float(base: f64, exp: f64) -> f64 {
    base.powf(exp)
}

/// Square root of non-negative `x` (`E6007` if `x < 0.0`).
pub fn sqrt_checked(x: f64, byte_start: u32, byte_end: u32) -> f64 {
    if x < 0.0 {
        abort_with_diagnostic(
            codes::E6007_VALUE_ERROR,
            &format!(
                "dominio matemático inválido en `sqrt`: argumento negativo `{}`",
                format_float(x)
            ),
            "`sqrt` requiere `x >= 0.0`",
            byte_start,
            byte_end,
        );
    }
    x.sqrt()
}

/// Floor of `f64` converted to `i64` (`E6002` if out of range / `NaN` / `inf`).
pub fn floor_to_int(x: f64, byte_start: u32, byte_end: u32) -> i64 {
    checked_f64_to_i64(x.floor(), "floor", byte_start, byte_end)
}

/// Ceiling of `f64` converted to `i64` (`E6002` if out of range / `NaN` / `inf`).
pub fn ceil_to_int(x: f64, byte_start: u32, byte_end: u32) -> i64 {
    checked_f64_to_i64(x.ceil(), "ceil", byte_start, byte_end)
}

/// Python-style round-half-to-even converted to `i64` (`E6002` if out of range / `NaN` / `inf`).
pub fn round_to_int(x: f64, byte_start: u32, byte_end: u32) -> i64 {
    checked_f64_to_i64(x.round_ties_even(), "round", byte_start, byte_end)
}

/// Clamps `val` to `[lo, hi]` (`E6007` if `lo > hi`).
pub fn clamp_int(val: i64, lo: i64, hi: i64, byte_start: u32, byte_end: u32) -> i64 {
    if lo > hi {
        abort_with_diagnostic(
            codes::E6007_VALUE_ERROR,
            &format!("rango inválido en `clamp_int`: mínimo `{lo}` mayor que máximo `{hi}`"),
            "se requiere `minimo <= maximo`",
            byte_start,
            byte_end,
        );
    }
    val.clamp(lo, hi)
}

/// Clamps `val` to `[lo, hi]` (`E6007` if `lo > hi` or bounds are `NaN`).
pub fn clamp_float(val: f64, lo: f64, hi: f64, byte_start: u32, byte_end: u32) -> f64 {
    if lo.is_nan() || hi.is_nan() || lo > hi {
        abort_with_diagnostic(
            codes::E6007_VALUE_ERROR,
            "rango inválido en `clamp_float`: se requiere `minimo <= maximo` sin límites `NaN`",
            "verifica los límites mínimo y máximo",
            byte_start,
            byte_end,
        );
    }
    if val.is_nan() {
        f64::NAN
    } else {
        val.clamp(lo, hi)
    }
}

/// Runtime assertion: aborts with `E6006` and `msg` if `cond == 0`.
pub fn assert_true(cond: u8, msg_handle: u64, byte_start: u32, byte_end: u32) {
    if cond == 0 {
        let msg = with_state(|state| state.get_str(msg_handle).to_owned());
        abort_with_diagnostic(
            codes::E6006_ASSERTION_FAILED,
            &format!("aserción fallida: {msg}"),
            "la condición de `assert_true` evaluó a `False`",
            byte_start,
            byte_end,
        );
    }
}

/// Unconditional user panic aborting with `E6006` and `msg`.
pub fn panic_msg(msg_handle: u64, byte_start: u32, byte_end: u32) -> ! {
    let msg = with_state(|state| state.get_str(msg_handle).to_owned());
    abort_with_diagnostic(
        codes::E6006_ASSERTION_FAILED,
        &format!("pánico explícito: {msg}"),
        "abortado por llamada a `panic(...)`",
        byte_start,
        byte_end,
    )
}

/// Reads an entire UTF-8 text file into the arena (`E6005` on I/O failure, `E6004` on OOM).
pub fn read_file(path_handle: u64, byte_start: u32, byte_end: u32) -> u64 {
    let path = with_state(|state| state.get_str(path_handle).to_owned());
    match fs::read_to_string(&path) {
        Ok(contents) => alloc_str_or_oom(contents, byte_start, byte_end),
        Err(err) => abort_with_diagnostic(
            codes::E6005_IO_ERROR,
            &format!("no se pudo leer el archivo `{path}`: {err}"),
            "fallo en `read_file`",
            byte_start,
            byte_end,
        ),
    }
}

/// Writes `content` to `path` (`E6005` on I/O failure).
pub fn write_file(path_handle: u64, content_handle: u64, byte_start: u32, byte_end: u32) {
    let (path, content) = with_state(|state| {
        (
            state.get_str(path_handle).to_owned(),
            state.get_str(content_handle).to_owned(),
        )
    });
    if let Err(err) = fs::write(&path, content) {
        abort_with_diagnostic(
            codes::E6005_IO_ERROR,
            &format!("no se pudo escribir el archivo `{path}`: {err}"),
            "fallo en `write_file`",
            byte_start,
            byte_end,
        );
    }
}

/// Appends `content` to `path`, creating the file if it does not exist (`E6005` on I/O failure).
pub fn append_file(path_handle: u64, content_handle: u64, byte_start: u32, byte_end: u32) {
    let (path, content) = with_state(|state| {
        (
            state.get_str(path_handle).to_owned(),
            state.get_str(content_handle).to_owned(),
        )
    });
    let res = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .and_then(|mut f| f.write_all(content.as_bytes()));
    if let Err(err) = res {
        abort_with_diagnostic(
            codes::E6005_IO_ERROR,
            &format!("no se pudo añadir contenido al archivo `{path}`: {err}"),
            "fallo en `append_file`",
            byte_start,
            byte_end,
        );
    }
}

/// Returns `1` if `path` exists on disk, `0` otherwise.
#[must_use]
pub fn file_exists(path_handle: u64) -> u8 {
    with_state(|state| u8::from(Path::new(state.get_str(path_handle)).exists()))
}

fn checked_f64_to_i64(val: f64, fn_name: &str, byte_start: u32, byte_end: u32) -> i64 {
    if (-9_223_372_036_854_775_808.0..9_223_372_036_854_775_808.0).contains(&val) {
        #[allow(clippy::cast_possible_truncation)]
        {
            val as i64
        }
    } else {
        abort_overflow(
            &format!("el resultado de `{fn_name}` no cabe en `int` (`i64`)"),
            byte_start,
            byte_end,
        )
    }
}

fn alloc_str_or_oom(s: String, byte_start: u32, byte_end: u32) -> u64 {
    with_state_mut(|state| state.alloc_owned_string(s))
        .unwrap_or_else(|| abort_oom(byte_start, byte_end))
}

fn abort_oom(byte_start: u32, byte_end: u32) -> ! {
    abort_with_diagnostic(
        codes::E6004_ALLOCATION_FAILURE,
        "fallo de asignación de memoria en la arena del runtime",
        "memoria agotada",
        byte_start,
        byte_end,
    )
}

fn abort_overflow(msg: &str, byte_start: u32, byte_end: u32) -> ! {
    abort_with_diagnostic(
        codes::E6002_INTEGER_OVERFLOW,
        msg,
        "desbordamiento fuera del rango de `i64`",
        byte_start,
        byte_end,
    )
}
