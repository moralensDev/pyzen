'use strict';

const vscode = require('vscode');
const { execFile } = require('child_process');
const fs = require('fs');
const path = require('path');
const core = require('./core');

const LANGUAGE_ID = 'pyzen';

/** @param {vscode.ExtensionContext} context */
function activate(context) {
  const diagnostics = vscode.languages.createDiagnosticCollection('pyzen');
  const output = vscode.window.createOutputChannel('Pyzen');
  context.subscriptions.push(diagnostics, output);

  const config = () => vscode.workspace.getConfiguration('pyzen');
  const compilerPath = () => config().get('compilerPath', 'pyzen') || 'pyzen';
  /** @type {Map<string, Set<string>>} */
  const publishedByOrigin = new Map();

  function projectRootFor(filePath) {
    return core.findProjectRoot(path.dirname(filePath), (candidate) => fs.existsSync(candidate));
  }

  function diagnosticToVsCode(targetUri, diagnostic) {
    const range = core.diagnosticRange(diagnostic);
    const vsRange = new vscode.Range(
      new vscode.Position(range.start.line, range.start.character),
      new vscode.Position(range.end.line, range.end.character),
    );
    const severity =
      diagnostic.severity === 'warning'
        ? vscode.DiagnosticSeverity.Warning
        : diagnostic.severity === 'note'
          ? vscode.DiagnosticSeverity.Information
          : vscode.DiagnosticSeverity.Error;
    const result = new vscode.Diagnostic(vsRange, core.diagnosticMessage(diagnostic), severity);
    result.code = diagnostic.code || undefined;
    result.source = 'pyzen';
    const related = core
      .secondaryLabels(diagnostic)
      .map(
        (label) =>
          new vscode.DiagnosticRelatedInformation(
            new vscode.Location(
              targetUri,
              new vscode.Range(
                new vscode.Position(label.start.line, label.start.character),
                new vscode.Position(label.end.line, label.end.character),
              ),
            ),
            label.message,
          ),
      );
    if (related.length > 0) {
      result.relatedInformation = related;
    }
    return result;
  }

  /**
   * Runs `pyzen check --format json` on `document` and publishes diagnostics
   * routed to each diagnostic's real source file (including imported modules).
   *
   * @param {vscode.TextDocument} document
   * @param {{silent?: boolean}} [options]
   */
  function checkDocument(document, options = {}) {
    if (!config().get('diagnostics.enabled', true) || document.languageId !== LANGUAGE_ID) {
      return;
    }
    const filePath = document.uri.fsPath;
    const originKey = path.resolve(filePath);
    const root = projectRootFor(filePath) || path.dirname(filePath);
    execFile(
      compilerPath(),
      ['check', '--format', 'json', filePath],
      { cwd: root, maxBuffer: 16 * 1024 * 1024 },
      (error, stdout, stderr) => {
        if (error && error.code === 'ENOENT') {
          if (!options.silent) {
            vscode.window
              .showWarningMessage(
                `No se encontró el compilador \`${compilerPath()}\`. Configura \`pyzen.compilerPath\`.`,
                'Abrir configuración',
              )
              .then((choice) => {
                if (choice === 'Abrir configuración') {
                  vscode.commands.executeCommand(
                    'workbench.action.openSettings',
                    'pyzen.compilerPath',
                  );
                }
              });
          }
          return;
        }
        const raw = stdout && stdout.trim() ? stdout : stderr;
        const parsed = core.parseDiagnostics(raw);
        if (parsed.length === 0 && error && !options.silent) {
          output.appendLine(raw || String(error.message || error));
          output.show(true);
        }

        const grouped = core.groupDiagnosticsByFile(parsed, originKey, root);
        const previousTargets = publishedByOrigin.get(originKey) || new Set();
        for (const oldPath of previousTargets) {
          if (!grouped.has(oldPath)) {
            diagnostics.delete(vscode.Uri.file(oldPath));
          }
        }

        const currentTargets = new Set();
        for (const [targetPath, fileDiagnostics] of grouped) {
          const targetUri =
            targetPath === originKey ? document.uri : vscode.Uri.file(targetPath);
          diagnostics.set(
            targetUri,
            fileDiagnostics.map((d) => diagnosticToVsCode(targetUri, d)),
          );
          if (fileDiagnostics.length > 0) {
            currentTargets.add(targetPath);
          }
        }
        publishedByOrigin.set(originKey, currentTargets);
      },
    );
  }

  function activePyzenEditor() {
    const editor = vscode.window.activeTextEditor;
    if (!editor || editor.document.languageId !== LANGUAGE_ID) {
      vscode.window.showInformationMessage('Abre un archivo `.pyzen` para usar este comando.');
      return undefined;
    }
    return editor;
  }

  function runInTerminal(commandLine, cwd) {
    const name = 'Pyzen';
    const existing = vscode.window.terminals.find((t) => t.name === name);
    const terminal = existing || vscode.window.createTerminal({ name, cwd });
    terminal.show(true);
    terminal.sendText(commandLine);
  }

  const quote = (value) => `"${value.replace(/"/g, '\\"')}"`;

  context.subscriptions.push(
    vscode.commands.registerCommand('pyzen.checkFile', () => {
      const editor = activePyzenEditor();
      if (!editor) {
        return;
      }
      checkDocument(editor.document, { silent: false });
      vscode.window.setStatusBarMessage('Pyzen: comprobando…', 2000);
    }),

    vscode.commands.registerCommand('pyzen.buildFile', () => {
      const editor = activePyzenEditor();
      if (!editor) {
        return;
      }
      const filePath = editor.document.uri.fsPath;
      runInTerminal(
        `${quote(compilerPath())} build ${quote(filePath)}`,
        projectRootFor(filePath) || path.dirname(filePath),
      );
    }),

    vscode.commands.registerCommand('pyzen.runFile', () => {
      const editor = activePyzenEditor();
      if (!editor) {
        return;
      }
      const filePath = editor.document.uri.fsPath;
      runInTerminal(
        `${quote(compilerPath())} run ${quote(filePath)}`,
        projectRootFor(filePath) || path.dirname(filePath),
      );
    }),

    vscode.commands.registerCommand('pyzen.testProject', () => {
      const editor = vscode.window.activeTextEditor;
      const root = editor ? projectRootFor(editor.document.uri.fsPath) : undefined;
      if (!root) {
        vscode.window.showInformationMessage('No se encontró `pyzen.toml` en el proyecto.');
        return;
      }
      runInTerminal(`${quote(compilerPath())} test`, root);
    }),

    vscode.workspace.onDidOpenTextDocument((document) => {
      if (config().get('diagnostics.onOpen', true)) {
        checkDocument(document, { silent: true });
      }
    }),

    vscode.workspace.onDidSaveTextDocument((document) => {
      if (config().get('diagnostics.onSave', true)) {
        checkDocument(document);
      }
    }),

    vscode.workspace.onDidCloseTextDocument((document) => {
      const originKey = path.resolve(document.uri.fsPath);
      const targets = publishedByOrigin.get(originKey);
      if (targets) {
        for (const targetPath of targets) {
          diagnostics.delete(vscode.Uri.file(targetPath));
        }
        publishedByOrigin.delete(originKey);
      }
      diagnostics.delete(document.uri);
    }),

    vscode.languages.registerDefinitionProvider(LANGUAGE_ID, {
      provideDefinition(document, position) {
        const line = document.lineAt(position.line).text;
        const word = core.wordAt(line, position.character);
        const definition = core.findDefinition(document.getText(), word);
        if (!definition) {
          return undefined;
        }
        const location = new vscode.Location(
          document.uri,
          new vscode.Position(definition.line, definition.character),
        );
        return location;
      },
    }),

    vscode.languages.registerHoverProvider(LANGUAGE_ID, {
      provideHover(document, position) {
        const line = document.lineAt(position.line).text;
        const word = core.wordAt(line, position.character);
        const help = core.builtinHelp(word);
        if (!help) {
          return undefined;
        }
        return new vscode.Hover(new vscode.MarkdownString(help));
      },
    }),

    vscode.languages.registerDocumentFormattingEditProvider(LANGUAGE_ID, {
      provideDocumentFormattingEdits(document) {
        const original = document.getText();
        const formatted = core.formatDocument(original);
        if (formatted === original) {
          return [];
        }
        const fullRange = new vscode.Range(document.positionAt(0), document.positionAt(original.length));
        return [vscode.TextEdit.replace(fullRange, formatted)];
      },
    }),

    vscode.languages.registerDocumentSymbolProvider(LANGUAGE_ID, {
      provideDocumentSymbols(document) {
        const symbols = core.collectSymbols(document.getText());
        const result = [];
        for (const [name, entries] of symbols) {
          const entry = entries[0];
          const kind =
            entry.kind === 'class'
              ? vscode.SymbolKind.Class
              : entry.kind === 'function'
                ? vscode.SymbolKind.Function
                : vscode.SymbolKind.Variable;
          result.push(
            new vscode.DocumentSymbol(
              name,
              entry.kind,
              kind,
              document.lineAt(entry.line).range,
              new vscode.Range(
                new vscode.Position(entry.line, entry.character),
                new vscode.Position(entry.line, entry.character + name.length),
              ),
            ),
          );
        }
        return result;
      },
    }),
  );
}

function deactivate() {}

module.exports = { activate, deactivate };
