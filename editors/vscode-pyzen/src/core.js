'use strict';

// Pure, dependency-free logic shared by the VS Code extension and its tests.
// Nothing in this file imports `vscode`, so it can run under plain Node.

/**
 * Parses the JSON diagnostics emitted by `pyzen check --format json`.
 * Tolerates empty, invalid or partial output and always returns an array.
 *
 * @param {string} output Raw stdout/stderr text from the compiler.
 * @returns {Array<object>} Normalized diagnostics (0-based line/column ranges).
 */
function parseDiagnostics(output) {
  const text = String(output || '').trim();
  if (!text) {
    return [];
  }
  let data;
  try {
    data = JSON.parse(text);
  } catch {
    return [];
  }
  const items = Array.isArray(data) ? data : [data];
  return items
    .filter((item) => item && typeof item === 'object')
    .map((item) => ({
      file: typeof item.file === 'string' ? item.file : '<desconocido>',
      code: typeof item.code === 'string' ? item.code : '',
      severity: normalizeSeverity(item.severity),
      message: typeof item.message === 'string' ? item.message : '',
      help: typeof item.help === 'string' ? item.help : null,
      notes: Array.isArray(item.notes) ? item.notes.filter((n) => typeof n === 'string') : [],
      labels: Array.isArray(item.labels)
        ? item.labels.filter(isUsableLabel).map(normalizeLabel)
        : [],
    }));
}

function normalizeSeverity(severity) {
  if (severity === 'warning') {
    return 'warning';
  }
  if (severity === 'note' || severity === 'info' || severity === 'hint') {
    return 'note';
  }
  return 'error';
}

function isUsableLabel(label) {
  return (
    label &&
    typeof label === 'object' &&
    Number.isFinite(label.start_line) &&
    Number.isFinite(label.start_column) &&
    Number.isFinite(label.end_line) &&
    Number.isFinite(label.end_column)
  );
}

function normalizeLabel(label) {
  return {
    style: label.style === 'secondary' ? 'secondary' : 'primary',
    message: typeof label.message === 'string' ? label.message : '',
    start: { line: toZeroBased(label.start_line), character: toZeroBased(label.start_column) },
    end: { line: toZeroBased(label.end_line), character: toZeroBased(label.end_column) },
  };
}

function toZeroBased(value) {
  return Math.max(0, Math.trunc(value) - 1);
}

/**
 * Primary range of a normalized diagnostic (falls back to the first label).
 *
 * @param {object} diagnostic Normalized diagnostic.
 * @returns {{start: {line: number, character: number}, end: {line: number, character: number}}}
 */
function diagnosticRange(diagnostic) {
  const labels = diagnostic.labels || [];
  const primary = labels.find((label) => label.style === 'primary') || labels[0];
  if (!primary) {
    return { start: { line: 0, character: 0 }, end: { line: 0, character: 0 } };
  }
  return { start: primary.start, end: primary.end };
}

/**
 * Full message shown in the editor, including compiler help when present.
 *
 * @param {object} diagnostic Normalized diagnostic.
 * @returns {string}
 */
function diagnosticMessage(diagnostic) {
  let message = diagnostic.message || '';
  if (diagnostic.help) {
    message += `\n\nAyuda: ${diagnostic.help}`;
  }
  for (const note of diagnostic.notes || []) {
    message += `\nNota: ${note}`;
  }
  return message;
}

/**
 * Secondary labels, shown as related information.
 *
 * @param {object} diagnostic Normalized diagnostic.
 * @returns {Array<object>}
 */
function secondaryLabels(diagnostic) {
  return (diagnostic.labels || []).filter((label) => label.style === 'secondary');
}

/**
 * Resolves the target file path reported by a compiler diagnostic.
 * Falls back to `fallbackFile` when the compiler reports no concrete path.
 *
 * @param {string|undefined|null} diagnosticFile `file` field from JSON output.
 * @param {string} fallbackFile Checked document path.
 * @param {string} cwd Working directory passed to `pyzen check`.
 * @returns {string} Absolute normalized file system path.
 */
function resolveDiagnosticFile(diagnosticFile, fallbackFile, cwd) {
  const path = require('path');
  const trimmed = typeof diagnosticFile === 'string' ? diagnosticFile.trim() : '';
  if (!trimmed || trimmed === '<desconocido>') {
    return path.resolve(fallbackFile);
  }
  if (path.isAbsolute(trimmed)) {
    return path.normalize(trimmed);
  }
  const base = cwd ? path.resolve(cwd) : path.dirname(path.resolve(fallbackFile));
  return path.resolve(base, trimmed);
}

/**
 * Groups normalized diagnostics by their resolved target file path.
 * Always includes `fallbackFile` (mapped to `[]` when clean) so callers clear
 * stale diagnostics on the checked document even when errors live in imports.
 *
 * @param {Array<object>} diagnostics Normalized diagnostics from `parseDiagnostics`.
 * @param {string} fallbackFile Checked document path.
 * @param {string} cwd Working directory passed to `pyzen check`.
 * @returns {Map<string, Array<object>>}
 */
function groupDiagnosticsByFile(diagnostics, fallbackFile, cwd) {
  const path = require('path');
  /** @type {Map<string, Array<object>>} */
  const grouped = new Map();
  if (fallbackFile) {
    grouped.set(path.resolve(fallbackFile), []);
  }
  for (const diagnostic of diagnostics || []) {
    const target = resolveDiagnosticFile(diagnostic && diagnostic.file, fallbackFile, cwd);
    const list = grouped.get(target);
    if (list) {
      list.push(diagnostic);
    } else {
      grouped.set(target, [diagnostic]);
    }
  }
  return grouped;
}

const SYMBOL_PATTERNS = [
  { regex: /^\s*class\s+([A-Za-z_]\w*)/, kind: 'class', group: 1 },
  { regex: /^\s*def\s+([A-Za-z_]\w*)/, kind: 'function', group: 1 },
  { regex: /^\s*([A-Za-z_]\w*)\s*:\s*[^=]+=/, kind: 'variable', group: 1 },
  { regex: /^\s*([A-Za-z_]\w*)\s*:\s*[^=]+$/, kind: 'field', group: 1 },
  { regex: /^\s*([A-Za-z_]\w*)\s*=(?!=)/, kind: 'variable', group: 1 },
];

/**
 * Collects top-level and member definitions from a Pyzen document.
 *
 * @param {string} text Document text.
 * @returns {Map<string, Array<{name: string, kind: string, line: number, character: number}>>}
 */
function collectSymbols(text) {
  /** @type {Map<string, Array<object>>} */
  const symbols = new Map();
  const lines = String(text || '').split(/\r?\n/);
  lines.forEach((line, lineIndex) => {
    for (const pattern of SYMBOL_PATTERNS) {
      const match = pattern.regex.exec(line);
      if (!match) {
        continue;
      }
      const name = match[pattern.group];
      const character = line.indexOf(name);
      const entry = { name, kind: pattern.kind, line: lineIndex, character };
      const existing = symbols.get(name);
      if (existing) {
        existing.push(entry);
      } else {
        symbols.set(name, [entry]);
      }
      break;
    }
  });
  return symbols;
}

/**
 * Finds the first definition of `word` in `text`.
 *
 * @param {string} text Document text.
 * @param {string} word Identifier under the cursor.
 * @returns {{name: string, kind: string, line: number, character: number}|null}
 */
function findDefinition(text, word) {
  if (!word) {
    return null;
  }
  const symbols = collectSymbols(text);
  const entries = symbols.get(word);
  return entries && entries.length > 0 ? entries[0] : null;
}

const HELP_ENTRIES = {
  print: '```pyzen\nprint(valor: int | float | bool | str) -> None\n```\nEscribe el valor y un salto de línea en stdout.',
  eprint: '```pyzen\neprint(valor: int | float | bool | str) -> None\n```\nEscribe en stderr.',
  len: '```pyzen\nlen(valor: str | list[T] | tuple[...]) -> int\n```\nLongitud en escalares Unicode o elementos.',
  range: '```pyzen\nrange(stop: int) -> range\nrange(start: int, stop: int) -> range\nrange(start: int, stop: int, step: int) -> range\n```\nSecuencia aritmética de enteros (`step != 0`).',
  int: '```pyzen\nint(x: int | float) -> int\n```\nIdentidad o truncamiento hacia cero.',
  float: '```pyzen\nfloat(x: int | float) -> float\n```\nConversión explícita a coma flotante.',
  str: '```pyzen\nstr(x: int | float | bool | str) -> str\n```\nRepresentación textual.',
  input: '```pyzen\ninput() -> str\n```\nLee una línea de stdin.',
  list_push: '```pyzen\nlist_push(xs: list[T], valor: T) -> None\n```\nAñade un elemento al final de la lista.',
  list_pop: '```pyzen\nlist_pop(xs: list[T]) -> T\n```\nExtrae el último elemento (`E6003` si está vacía).',
  assert_true: '```pyzen\nassert_true(cond: bool, mensaje: str) -> None\n```\nAborta con `E6006` si la condición es falsa.',
  panic: '```pyzen\npanic(mensaje: str) -> None\n```\nAborta con `E6006`.',
  self: '`self` es la instancia actual dentro de un método de clase. Debe ser el primer parámetro.',
  class: '```pyzen\nclass Nombre:\n    campo: Tipo\n\n    def __init__(self, ...) -> None:\n        ...\n```\nDeclara una clase con campos tipados y métodos. No hay herencia en Pyzen 0.1.',
  def: '```pyzen\ndef nombre(param: Tipo) -> TipoRetorno:\n    ...\n```\nDeclara una función o un método (con `self` como primer parámetro).',
  if: '`if condición:` / `elif` / `else`. La condición debe ser `bool`.',
  while: '`while condición:` La condición debe ser `bool`.',
  for: '`for variable in iterable:` Itera sobre `range`, `list[T]` o tuplas homogéneas.',
  return: '`return` o `return expresión`. En funciones `-> None` no se devuelve valor.',
  import: '`import modulo` / `from modulo import simbolo`. Los módulos forman un grafo acíclico.',
};

/**
 * Markdown hover text for a known builtin, keyword or type.
 *
 * @param {string} word Identifier under the cursor.
 * @returns {string|null}
 */
function builtinHelp(word) {
  if (!word) {
    return null;
  }
  if (Object.prototype.hasOwnProperty.call(HELP_ENTRIES, word)) {
    return HELP_ENTRIES[word];
  }
  if (['int', 'float', 'bool', 'str', 'range', 'None'].includes(word)) {
    return `Tipo de Pyzen \`${word}\`.`;
  }
  return null;
}

/**
 * Conservative "basic formatting": strips trailing whitespace on every line and
 * guarantees a single final newline. It never re-indents code.
 *
 * @param {string} text Document text.
 * @returns {string}
 */
function formatDocument(text) {
  const lines = String(text || '').split(/\r?\n/).map((line) => line.replace(/[ \t]+$/, ''));
  const formatted = lines.join('\n').replace(/\n+$/, '');
  return formatted.length === 0 ? '' : `${formatted}\n`;
}

/**
 * Walks up from `startDir` looking for `pyzen.toml`.
 *
 * @param {string} startDir Absolute starting directory.
 * @param {(candidate: string) => boolean} fileExists Predicate for tests/IO.
 * @returns {string|null} Directory containing `pyzen.toml`, or null.
 */
function findProjectRoot(startDir, fileExists) {
  const path = require('path');
  let current = path.resolve(startDir);
  for (;;) {
    if (fileExists(path.join(current, 'pyzen.toml'))) {
      return current;
    }
    const parent = path.dirname(current);
    if (parent === current) {
      return null;
    }
    current = parent;
  }
}

/**
 * Extracts the identifier at a 0-based line/character position.
 *
 * @param {string} line Line text.
 * @param {number} character 0-based character offset.
 * @returns {string} Identifier (empty when the position is not on one).
 */
function wordAt(line, character) {
  const isWord = (ch) => /[A-Za-z0-9_]/.test(ch);
  if (!line || character < 0 || character > line.length) {
    return '';
  }
  let start = character;
  while (start > 0 && isWord(line[start - 1])) {
    start -= 1;
  }
  let end = character;
  while (end < line.length && isWord(line[end])) {
    end += 1;
  }
  return line.slice(start, end);
}

module.exports = {
  parseDiagnostics,
  diagnosticRange,
  diagnosticMessage,
  secondaryLabels,
  resolveDiagnosticFile,
  groupDiagnosticsByFile,
  collectSymbols,
  findDefinition,
  builtinHelp,
  formatDocument,
  findProjectRoot,
  wordAt,
};
