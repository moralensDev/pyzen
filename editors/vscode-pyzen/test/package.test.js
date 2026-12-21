'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

const root = path.join(__dirname, '..');

function readJson(relative) {
  return JSON.parse(fs.readFileSync(path.join(root, relative), 'utf8'));
}

test('package.json declares the Pyzen language, grammar, commands and settings', () => {
  const pkg = readJson('package.json');
  assert.equal(pkg.engines.vscode.startsWith('^'), true);
  assert.equal(pkg.main, './src/extension.js');
  // VS Code >= 1.74 generates activation events from contributions; declaring
  // them manually triggers a warning.
  assert.equal(pkg.activationEvents, undefined);

  const [language] = pkg.contributes.languages;
  assert.equal(language.id, 'pyzen');
  assert.deepEqual(language.extensions, ['.pyzen']);

  const [grammar] = pkg.contributes.grammars;
  assert.equal(grammar.scopeName, 'source.pyzen');

  const commands = pkg.contributes.commands.map((command) => command.command);
  for (const expected of ['pyzen.checkFile', 'pyzen.buildFile', 'pyzen.runFile', 'pyzen.testProject']) {
    assert.ok(commands.includes(expected), `missing command ${expected}`);
  }

  const settings = Object.keys(pkg.contributes.configuration.properties);
  assert.ok(settings.includes('pyzen.compilerPath'));
  assert.ok(settings.includes('pyzen.diagnostics.enabled'));
});

test('the TextMate grammar is valid JSON with well-formed regexes', () => {
  const grammar = readJson('syntaxes/pyzen.tmLanguage.json');
  assert.equal(grammar.scopeName, 'source.pyzen');
  assert.ok(Array.isArray(grammar.patterns) && grammar.patterns.length > 0);

  const visit = (node) => {
    if (!node || typeof node !== 'object') {
      return;
    }
    for (const [key, value] of Object.entries(node)) {
      if ((key === 'match' || key === 'begin' || key === 'end') && typeof value === 'string') {
        assert.doesNotThrow(() => new RegExp(value), `invalid regex for ${key}: ${value}`);
      } else {
        visit(value);
      }
    }
  };
  visit(grammar);
});

test('language-configuration.json is valid and defines comments and brackets', () => {
  const config = readJson('language-configuration.json');
  assert.equal(config.comments.lineComment, '#');
  assert.ok(config.brackets.some(([open]) => open === '('));
  assert.ok(config.indentationRules.increaseIndentPattern);
});
