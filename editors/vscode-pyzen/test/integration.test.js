'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { spawnSync } = require('node:child_process');
const core = require('../src/core');

// Contract test between the extension and the real `pyzen` CLI. It is skipped
// when the compiler binary has not been built in this checkout.
const repoRoot = path.resolve(__dirname, '..', '..', '..');
const compiler = process.env.PYZEN_BIN || path.join(repoRoot, 'target', 'debug', 'pyzen');
const hasCompiler = fs.existsSync(compiler);

test('real compiler JSON output maps to editor diagnostics', { skip: !hasCompiler }, () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'pyzen-vscode-'));
  try {
    const badFile = path.join(dir, 'bad.pyzen');
    fs.writeFileSync(badFile, 'x: int = "texto"\n');

    const bad = spawnSync(compiler, ['check', '--format', 'json', badFile], {
      cwd: dir,
      encoding: 'utf8',
    });
    assert.equal(bad.status, 1, `stderr: ${bad.stderr}`);
    const diagnostics = core.parseDiagnostics(bad.stderr);
    assert.ok(diagnostics.length > 0, `stderr: ${bad.stderr}`);
    const typeError = diagnostics.find((diagnostic) => diagnostic.code === 'E0301');
    assert.ok(typeError, `expected E0301, got ${diagnostics.map((d) => d.code)}`);
    const range = core.diagnosticRange(typeError);
    assert.equal(range.start.line, 0);
    assert.ok(range.start.character >= 0);

    const goodFile = path.join(dir, 'good.pyzen');
    fs.writeFileSync(goodFile, 'x: int = 1\nprint(x)\n');
    const good = spawnSync(compiler, ['check', '--format', 'json', goodFile], {
      cwd: dir,
      encoding: 'utf8',
    });
    assert.equal(good.status, 0, `stderr: ${good.stderr}`);
    assert.deepEqual(core.parseDiagnostics(good.stderr), []);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});
