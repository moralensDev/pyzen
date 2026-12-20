//! Multi-module dependency graph resolution, cycle detection (`E2010`), and topological type-checking (Phase 12).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use pyzen_ast::{Ident, Program, StmtKind};
use pyzen_diagnostics::{Diagnostic, codes};
use pyzen_parser::parse;
use pyzen_source::{SourceFile, Span};

use crate::checker::Checker;
use crate::types::SemanticModel;

/// Error returned by a [`ModuleResolver`] when locating a module source file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModuleResolveError {
    /// Target module `.pyzen` file does not exist in any configured root (`E2009`).
    NotFound {
        /// Candidate paths checked by the resolver.
        searched: Vec<String>,
    },
    /// Invalid or broken local dependency configuration (`E2012`).
    DependencyError(String),
    /// Filesystem / UTF-8 read failure (`E7003`).
    IoError(String),
}

/// Pluggable loader translating logical dotted module paths (`"geometria.circulo"`)
/// into UTF-8 [`SourceFile`]s.
pub trait ModuleResolver {
    /// Resolves `module_path` (e.g. `"util.math"`) into its [`SourceFile`].
    ///
    /// # Errors
    ///
    /// Returns [`ModuleResolveError`] if the module cannot be found or read.
    fn resolve_module(&mut self, module_path: &str) -> Result<SourceFile, ModuleResolveError>;

    /// Context-aware resolution when `module_path` is imported from `current_module_id`.
    ///
    /// Returns `(canonical_module_id, source_file)`. By default delegates to [`Self::resolve_module`]
    /// with `canonical_module_id == module_path`.
    ///
    /// # Errors
    ///
    /// Returns [`ModuleResolveError`] if the module cannot be found or read.
    fn resolve_module_in_context(
        &mut self,
        current_module_id: &str,
        module_path: &str,
    ) -> Result<(String, SourceFile), ModuleResolveError> {
        let _ = current_module_id;
        self.resolve_module(module_path)
            .map(|src| (module_path.to_owned(), src))
    }
}

/// Local dependency root binding a package prefix (e.g. `"util"`) to a directory and entry file.
#[derive(Clone, Debug)]
pub struct LocalDependencyRoot {
    /// Dependency package name declared under `[dependencies]`.
    pub name: String,
    /// Primary source directory of the dependency (`<dep>/src` or `<dep>`).
    pub source_dir: PathBuf,
    /// Entry `.pyzen` file of the dependency (used when `import <name>` is written directly).
    pub entry_file: PathBuf,
}

/// Deterministic filesystem-backed [`ModuleResolver`] for single-directory scripts and `pyzen.toml` projects.
#[derive(Clone, Debug)]
pub struct FileSystemResolver {
    primary_root: PathBuf,
    display_base: PathBuf,
    dependencies: BTreeMap<String, LocalDependencyRoot>,
    loaded_files: Vec<PathBuf>,
}

impl FileSystemResolver {
    /// Creates a resolver rooted at `primary_root`, formatting diagnostic filenames relative to `display_base`.
    #[must_use]
    pub fn new(primary_root: PathBuf, display_base: PathBuf) -> Self {
        Self {
            primary_root,
            display_base,
            dependencies: BTreeMap::new(),
            loaded_files: Vec::new(),
        }
    }

    /// Registers a named local package dependency (`[dependencies]` in `pyzen.toml`).
    pub fn add_dependency(&mut self, dep: LocalDependencyRoot) {
        self.dependencies.insert(dep.name.clone(), dep);
    }

    /// Returns all concrete `.pyzen` file paths loaded during resolution (sorted & deduplicated).
    #[must_use]
    pub fn loaded_files(&self) -> Vec<PathBuf> {
        let mut out = self.loaded_files.clone();
        out.sort();
        out.dedup();
        out
    }

    fn read_candidate(&mut self, path: &Path) -> Result<SourceFile, ModuleResolveError> {
        let text = fs::read_to_string(path).map_err(|err| {
            ModuleResolveError::IoError(format!(
                "no se pudo leer el módulo `{}`: {err}",
                path.display()
            ))
        })?;
        self.loaded_files.push(path.to_path_buf());
        let display = path
            .strip_prefix(&self.display_base)
            .unwrap_or(path)
            .to_string_lossy()
            .into_owned();
        Ok(SourceFile::new(display, text))
    }
}

impl ModuleResolver for FileSystemResolver {
    fn resolve_module(&mut self, module_path: &str) -> Result<SourceFile, ModuleResolveError> {
        let segments: Vec<&str> = module_path.split('.').collect();
        let mut searched = Vec::new();

        // 1. Check primary project source root (`<primary_root>/a/b.pyzen`).
        let mut primary_candidate = self.primary_root.clone();
        for seg in &segments {
            primary_candidate.push(seg);
        }
        primary_candidate.set_extension("pyzen");
        if primary_candidate.is_file() {
            return self.read_candidate(&primary_candidate);
        }
        searched.push(primary_candidate.display().to_string());

        // 2. Check named local `[dependencies]` (`import dep` or `import dep.sub`).
        if let Some(&first) = segments.first()
            && let Some(dep) = self.dependencies.get(first).cloned()
        {
            if segments.len() == 1 {
                if dep.entry_file.is_file() {
                    return self.read_candidate(&dep.entry_file);
                }
                searched.push(dep.entry_file.display().to_string());
            } else {
                let mut sub_candidate = dep.source_dir.clone();
                for seg in &segments[1..] {
                    sub_candidate.push(seg);
                }
                sub_candidate.set_extension("pyzen");
                if sub_candidate.is_file() {
                    return self.read_candidate(&sub_candidate);
                }
                searched.push(sub_candidate.display().to_string());
            }
        }

        Err(ModuleResolveError::NotFound { searched })
    }

    fn resolve_module_in_context(
        &mut self,
        current_module_id: &str,
        module_path: &str,
    ) -> Result<(String, SourceFile), ModuleResolveError> {
        let current_pkg = current_module_id
            .split('.')
            .next()
            .filter(|p| !p.is_empty() && self.dependencies.contains_key(*p));

        if let Some(pkg_name) = current_pkg
            && let Some(pkg_dep) = self.dependencies.get(pkg_name).cloned()
        {
            let segments: Vec<&str> = module_path.split('.').collect();
            let mut searched = Vec::new();

            // 1. Package-internal sibling/submodule import (e.g. `from constantes import PI` inside `matematicas`).
            if segments.first().copied() != Some(pkg_name) {
                let mut internal_cand = pkg_dep.source_dir.clone();
                for seg in &segments {
                    internal_cand.push(seg);
                }
                internal_cand.set_extension("pyzen");
                if internal_cand.is_file() {
                    let canonical = format!("{pkg_name}.{module_path}");
                    return self.read_candidate(&internal_cand).map(|s| (canonical, s));
                }
                searched.push(internal_cand.display().to_string());
            }

            // 2. Named local dependencies (including explicit self-qualified `import matematicas.constantes` or transitive deps).
            if let Some(&first) = segments.first()
                && let Some(dep) = self.dependencies.get(first).cloned()
            {
                if segments.len() == 1 {
                    if dep.entry_file.is_file() {
                        return self
                            .read_candidate(&dep.entry_file)
                            .map(|s| (module_path.to_owned(), s));
                    }
                    searched.push(dep.entry_file.display().to_string());
                } else {
                    let mut sub_candidate = dep.source_dir.clone();
                    for seg in &segments[1..] {
                        sub_candidate.push(seg);
                    }
                    sub_candidate.set_extension("pyzen");
                    if sub_candidate.is_file() {
                        return self
                            .read_candidate(&sub_candidate)
                            .map(|s| (module_path.to_owned(), s));
                    }
                    searched.push(sub_candidate.display().to_string());
                }
            }

            return Err(ModuleResolveError::NotFound { searched });
        }

        self.resolve_module(module_path)
            .map(|s| (module_path.to_owned(), s))
    }
}

/// In-memory [`ModuleResolver`] useful for compiler unit tests and LSP/IDE virtual workspaces.
#[derive(Clone, Debug, Default)]
pub struct InMemoryResolver {
    modules: BTreeMap<String, SourceFile>,
}

impl InMemoryResolver {
    /// Creates an empty in-memory module map.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers virtual module `module_path` (e.g. `"util.math"`) with `filename` and `source_text`.
    pub fn insert(
        &mut self,
        module_path: impl Into<String>,
        filename: impl Into<String>,
        source_text: impl Into<String>,
    ) {
        let key = module_path.into();
        self.modules
            .insert(key, SourceFile::new(filename.into(), source_text.into()));
    }
}

impl ModuleResolver for InMemoryResolver {
    fn resolve_module(&mut self, module_path: &str) -> Result<SourceFile, ModuleResolveError> {
        self.modules
            .get(module_path)
            .cloned()
            .ok_or_else(|| ModuleResolveError::NotFound {
                searched: vec![format!("{}.pyzen", module_path.replace('.', "/"))],
            })
    }
}

/// A single parsed and type-checked module inside a resolved [`ModuleGraphOutput`].
#[derive(Clone, Debug)]
pub struct CheckedModule {
    /// Logical dotted module name (`""` for the entry module, `"a.b"` for imported modules).
    pub id: String,
    /// `true` iff this module is the program's entry point.
    pub is_entry: bool,
    /// Originating [`SourceFile`] (carrying the module's display path for diagnostics).
    pub source: SourceFile,
    /// Parsed AST of this module.
    pub program: Program,
    /// Type-checked [`SemanticModel`] of this module.
    pub model: SemanticModel,
}

/// A [`Diagnostic`] paired with the exact [`SourceFile`] of the module that produced it.
#[derive(Clone, Debug)]
pub struct ModuleDiagnostic {
    /// Originating module source file.
    pub source: SourceFile,
    /// Structured compiler diagnostic.
    pub diagnostic: Diagnostic,
}

/// Complete output of multi-module dependency resolution and semantic analysis.
#[derive(Clone, Debug)]
pub struct ModuleGraphOutput {
    /// Modules ordered in **topological dependency order** (dependencies first, entry module last).
    pub modules: Vec<CheckedModule>,
    /// Accumulated diagnostics across all modules, each paired with its originating [`SourceFile`].
    pub diagnostics: Vec<ModuleDiagnostic>,
}

impl ModuleGraphOutput {
    /// Returns `true` if any module emitted an error-level diagnostic.
    #[must_use]
    pub fn has_errors(&self) -> bool {
        self.diagnostics.iter().any(|md| md.diagnostic.is_error())
    }
}

/// Resolves, cycle-checks, and statically type-checks an entry [`SourceFile`] together with all
/// transitive `import` / `from ... import ...` dependencies via `resolver`.
///
/// `entry_module_name` (e.g. `Some("main")` for `src/main.pyzen`) allows detecting cycles that
/// import the entry module back by name (`main -> a -> main`).
pub fn check_module_graph(
    entry_source: SourceFile,
    entry_module_name: Option<&str>,
    resolver: &mut dyn ModuleResolver,
) -> ModuleGraphOutput {
    let mut builder = GraphBuilder {
        resolver,
        visiting: Vec::new(),
        checked_models: BTreeMap::new(),
        ordered_modules: Vec::new(),
        diagnostics: Vec::new(),
    };

    let root_label = entry_module_name
        .filter(|s| !s.is_empty())
        .unwrap_or("<entrada>")
        .to_owned();
    builder.visiting.push(root_label);
    builder.process_source("", true, entry_source);
    builder.visiting.pop();

    ModuleGraphOutput {
        modules: builder.ordered_modules,
        diagnostics: builder.diagnostics,
    }
}

struct GraphBuilder<'r> {
    resolver: &'r mut dyn ModuleResolver,
    visiting: Vec<String>,
    checked_models: BTreeMap<String, SemanticModel>,
    ordered_modules: Vec<CheckedModule>,
    diagnostics: Vec<ModuleDiagnostic>,
}

impl GraphBuilder<'_> {
    fn process_source(&mut self, mod_id: &str, is_entry: bool, source: SourceFile) {
        let parsed = parse(&source);
        let imports = extract_top_level_imports(&parsed.program);
        let mut suppressed_missing = BTreeSet::new();
        let mut import_id_remap = BTreeMap::new();

        for (raw_dep_path, import_span) in imports {
            // Quick cycle check when raw_dep_path itself is already on the active visiting stack
            // (or scoped `<pkg>.<raw_dep_path>` when inside a dependency package).
            let scoped_guess = mod_id
                .split('.')
                .next()
                .filter(|p| !p.is_empty() && !raw_dep_path.starts_with(&format!("{p}.")))
                .map(|p| format!("{p}.{raw_dep_path}"));

            let active_cycle_pos = self
                .visiting
                .iter()
                .position(|m| m == &raw_dep_path || scoped_guess.as_deref() == Some(m.as_str()));

            if let Some(cycle_pos) = active_cycle_pos {
                let target_label = self.visiting[cycle_pos].clone();
                let mut chain: Vec<&str> = self.visiting[cycle_pos..]
                    .iter()
                    .map(String::as_str)
                    .collect();
                chain.push(&target_label);
                let formatted_chain = chain.join(" -> ");
                self.diagnostics.push(ModuleDiagnostic {
                    source: source.clone(),
                    diagnostic: Diagnostic::error(
                        codes::E2010_CIRCULAR_IMPORT,
                        format!("ciclo de importación detectado: {formatted_chain}"),
                    )
                    .with_label(
                        import_span,
                        "esta importación cierra una dependencia circular entre módulos",
                    ),
                });
                suppressed_missing.insert(raw_dep_path);
                continue;
            }

            if self.checked_models.contains_key(&raw_dep_path) {
                continue;
            }
            if let Some(ref guessed) = scoped_guess
                && self.checked_models.contains_key(guessed)
            {
                import_id_remap.insert(raw_dep_path, guessed.clone());
                continue;
            }

            match self
                .resolver
                .resolve_module_in_context(mod_id, &raw_dep_path)
            {
                Ok((canonical_id, dep_source)) => {
                    if canonical_id != raw_dep_path {
                        import_id_remap.insert(raw_dep_path.clone(), canonical_id.clone());
                    }
                    if let Some(cycle_pos) = self.visiting.iter().position(|m| m == &canonical_id) {
                        let mut chain: Vec<&str> = self.visiting[cycle_pos..]
                            .iter()
                            .map(String::as_str)
                            .collect();
                        chain.push(&canonical_id);
                        let formatted_chain = chain.join(" -> ");
                        self.diagnostics.push(ModuleDiagnostic {
                            source: source.clone(),
                            diagnostic: Diagnostic::error(
                                codes::E2010_CIRCULAR_IMPORT,
                                format!("ciclo de importación detectado: {formatted_chain}"),
                            )
                            .with_label(
                                import_span,
                                "esta importación cierra una dependencia circular entre módulos",
                            ),
                        });
                        suppressed_missing.insert(raw_dep_path);
                        continue;
                    }
                    if !self.checked_models.contains_key(&canonical_id) {
                        self.visiting.push(canonical_id.clone());
                        self.process_source(&canonical_id, false, dep_source);
                        self.visiting.pop();
                    }
                }
                Err(ModuleResolveError::NotFound { searched }) => {
                    let note = if searched.is_empty() {
                        String::new()
                    } else {
                        format!("rutas buscadas: {}", searched.join(", "))
                    };
                    let mut diag = Diagnostic::error(
                        codes::E2009_MODULE_NOT_FOUND,
                        format!("no se encontró el módulo `{raw_dep_path}`"),
                    )
                    .with_label(import_span, "módulo inexistente");
                    if !note.is_empty() {
                        diag = diag.with_note(note);
                    }
                    self.diagnostics.push(ModuleDiagnostic {
                        source: source.clone(),
                        diagnostic: diag,
                    });
                    suppressed_missing.insert(raw_dep_path);
                }
                Err(ModuleResolveError::DependencyError(msg)) => {
                    self.diagnostics.push(ModuleDiagnostic {
                        source: source.clone(),
                        diagnostic: Diagnostic::error(codes::E2012_DEPENDENCY_ERROR, msg)
                            .with_label(import_span, "dependencia local inválida"),
                    });
                    suppressed_missing.insert(raw_dep_path);
                }
                Err(ModuleResolveError::IoError(msg)) => {
                    self.diagnostics.push(ModuleDiagnostic {
                        source: source.clone(),
                        diagnostic: Diagnostic::error(codes::E7003_FILE_IO_ERROR, msg)
                            .with_label(import_span, "error al leer el archivo del módulo"),
                    });
                    suppressed_missing.insert(raw_dep_path);
                }
            }
        }

        let (model, mod_diags) = Checker::with_imports(
            parsed.diagnostics,
            Some(&self.checked_models),
            Some(&suppressed_missing),
            Some(&import_id_remap),
            mod_id.to_owned(),
        )
        .check_program(&parsed.program);

        for d in mod_diags {
            self.diagnostics.push(ModuleDiagnostic {
                source: source.clone(),
                diagnostic: d,
            });
        }

        if !is_entry {
            self.checked_models.insert(mod_id.to_owned(), model.clone());
        }

        self.ordered_modules.push(CheckedModule {
            id: mod_id.to_owned(),
            is_entry,
            source,
            program: parsed.program,
            model,
        });
    }
}

fn extract_top_level_imports(program: &Program) -> Vec<(String, Span)> {
    let mut out = Vec::new();
    for stmt in &program.statements {
        match &stmt.kind {
            StmtKind::Import { module, .. } | StmtKind::FromImport { module, .. } => {
                out.push((join_idents(module), stmt.span));
            }
            _ => {}
        }
    }
    out
}

fn join_idents(segments: &[Ident]) -> String {
    segments
        .iter()
        .map(|id| id.name.as_str())
        .collect::<Vec<_>>()
        .join(".")
}
