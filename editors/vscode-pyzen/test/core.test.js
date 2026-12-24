'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const path = require('node:path');
const core = require('../src/core');

const REAL_DIAGNOSTIC = JSON.stringify([
  {
    file: 'bad.pyzen',
    code: 'E2013',
    severity: 'error',
    message: 'el campo `y` no está inicializado en todas las rutas de `__init__`',
    labels: [
      {
        style: 'primary',
        message: 'ruta con campos sin asignar',
        byte_start: 39,
        byte_end: 47,
        start_line: 4,
        start_column: 9,
        end_line: 4,
        end_column: 17,
      },
      {
        style: 'secondary',
        message: 'campo declarado aquí',
        byte_start: 24,
        byte_end: 30,
        start_line: 3,
        start_column: 5,
        end_line: 3,
        end_column: 11,
      },
    ],
    notes: ['nota de ejemplo'],
    help: 'añade `self.y = ...` en `__init__`',
  },
]);

test('parseDiagnostics converts 1-based compiler positions to 0-based ranges', () => {
  const [diagnostic] = core.parseDiagnostics(REAL_DIAGNOSTIC);
  assert.equal(diagnostic.code, 'E2013');
  assert.equal(diagnostic.severity, 'error');
  assert.deepEqual(core.diagnosticRange(diagnostic), {
    start: { line: 3, character: 8 },
    end: { line: 3, character: 16 },
  });
  assert.equal(core.secondaryLabels(diagnostic).length, 1);
});

test('parseDiagnostics tolerates empty, invalid and partial output', () => {
  assert.deepEqual(core.parseDiagnostics(''), []);
  assert.deepEqual(core.parseDiagnostics('no es json'), []);
  assert.deepEqual(core.parseDiagnostics('null'), []);
  const [partial] = core.parseDiagnostics('[{"message": "sin etiquetas"}]');
  assert.equal(partial.message, 'sin etiquetas');
  assert.deepEqual(partial.labels, []);
  assert.deepEqual(core.diagnosticRange(partial), {
    start: { line: 0, character: 0 },
    end: { line: 0, character: 0 },
  });
});

test('diagnosticMessage includes help and notes', () => {
  const [diagnostic] = core.parseDiagnostics(REAL_DIAGNOSTIC);
  const message = core.diagnosticMessage(diagnostic);
  assert.match(message, /Ayuda: añade/);
  assert.match(message, /Nota: nota de ejemplo/);
});

test('collectSymbols and findDefinition index classes, functions and variables', () => {
  const source = [
    'class Usuario:',
    '    nombre: str',
    '    edad: int',
    '',
    '    def __init__(self, nombre: str) -> None:',
    '        self.nombre = nombre',
    '',
    '    def saludar(self) -> str:',
    '        return self.nombre',
    '',
    'def crear() -> Usuario:',
    '    return Usuario("Ana", 30)',
    '',
    'u: Usuario = crear()',
  ].join('\n');

  const symbols = core.collectSymbols(source);
  assert.deepEqual(
    symbols.get('Usuario').map((entry) => entry.kind),
    ['class'],
  );
  assert.deepEqual(
    symbols.get('crear').map((entry) => entry.kind),
    ['function'],
  );
  assert.deepEqual(
    symbols.get('edad').map((entry) => entry.kind),
    ['field'],
  );
  assert.deepEqual(
    symbols.get('u').map((entry) => entry.kind),
    ['variable'],
  );

  const definition = core.findDefinition(source, 'saludar');
  assert.equal(definition.line, 7);
  assert.equal(definition.kind, 'function');
  assert.equal(core.findDefinition(source, 'inexistente'), null);
});

test('formatDocument trims trailing whitespace and normalizes the final newline', () => {
  assert.equal(core.formatDocument('x: int = 1   \n\n\n'), 'x: int = 1\n');
  assert.equal(core.formatDocument(''), '');
  assert.equal(core.formatDocument('a = 1\n  b = 2\t'), 'a = 1\n  b = 2\n');
});

test('findProjectRoot walks up until pyzen.toml', () => {
  const existing = new Set(['/work/proj/pyzen.toml']);
  const root = core.findProjectRoot('/work/proj/src/sub', (candidate) =>
    existing.has(path.normalize(candidate)),
  );
  assert.equal(root, path.resolve('/work/proj'));
  assert.equal(core.findProjectRoot('/other/dir', () => false), null);
});

test('wordAt extracts identifiers around a position', () => {
  assert.equal(core.wordAt('print(valor)', 2), 'print');
  assert.equal(core.wordAt('print(valor)', 8), 'valor');
  assert.equal(core.wordAt('print(valor)', 5), 'print');
  assert.equal(core.wordAt('  x', 1), '');
  assert.equal(core.wordAt('', 0), '');
});

test('builtinHelp knows builtins, keywords and types', () => {
  assert.match(core.builtinHelp('len'), /longitud|Longitud/);
  assert.match(core.builtinHelp('class'), /herencia/);
  assert.match(core.builtinHelp('int'), /truncamiento/);
  assert.equal(core.builtinHelp('variable_desconocida'), null);
  assert.equal(core.builtinHelp(''), null);
});

test('groupDiagnosticsByFile routes multi-module diagnostics to each file and clears origin', () => {
  const root = path.resolve('/work/app');
  const mainFile = path.join(root, 'src', 'main.pyzen');
  const utilFile = path.join(root, 'src', 'util.pyzen');
  const parsed = core.parseDiagnostics(
    JSON.stringify([
      {
        file: 'src/util.pyzen',
        code: 'E0301',
        severity: 'error',
        message: 'tipo incompatible',
        labels: [],
      },
      {
        file: '<desconocido>',
        code: 'E7001',
        severity: 'error',
        message: 'fallo sin archivo',
        labels: [],
      },
    ]),
  );

  const grouped = core.groupDiagnosticsByFile(parsed, mainFile, root);
  assert.equal(grouped.get(utilFile).length, 1);
  assert.equal(grouped.get(utilFile)[0].code, 'E0301');
  assert.equal(grouped.get(mainFile).length, 1);
  assert.equal(grouped.get(mainFile)[0].code, 'E7001');

  const onlyImported = core.groupDiagnosticsByFile([parsed[0]], mainFile, root);
  assert.deepEqual(onlyImported.get(mainFile), []);
  assert.equal(onlyImported.get(utilFile).length, 1);
});
