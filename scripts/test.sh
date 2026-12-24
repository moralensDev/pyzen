#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

if [[ -d "${HOME}/.cargo/bin" ]]; then
    export PATH="${HOME}/.cargo/bin:${PATH}"
fi

cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo build --workspace
cargo test --workspace

# Extensión de VS Code (solo si Node está disponible; no es dependencia del compilador).
if command -v node >/dev/null 2>&1; then
    (cd editors/vscode-pyzen && node --test test/core.test.js test/package.test.js test/integration.test.js)
fi

# Integración de PyCharm (instalador probado en un directorio temporal).
editors/pycharm-pyzen/test/install_test.sh
