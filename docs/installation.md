# Guía de instalación, actualización y verificación de Pyzen

**Versión:** 0.1.0  
**Plataforma verificada en esta entrega:** Linux `x86-64` (`x86_64-unknown-linux-gnu`)

Pyzen se distribuye como un compilador nativo autónomo (`pyzen`) acompañado de
su biblioteca estática de runtime y biblioteca estándar (`libpyzen_runtime.a`),
la extensión de VS Code, el bundle TextMate para PyCharm y ejemplos listos para
compilar. **No requiere tener Python ni Rust instalados** en el equipo donde se
instala el paquete binario.

---

## 1. Requisitos del sistema

En el equipo de destino (Linux `x86-64`):

- Un enlazador/compilador C estándar disponible como `cc` (por ejemplo `gcc` o
  `clang`, habitual mediante `sudo apt install build-essential` en
  Debian/Ubuntu o `sudo dnf install gcc` en Fedora).
- `tar` y `sha256sum` (o `shasum`) para extraer y verificar el paquete.
- **Opcional:** Visual Studio Code `>= 1.85` o PyCharm `>= 2025.3` si deseas
  integración con editor.

### Estado honesto de plataformas (Pyzen 0.1.0)

| Plataforma | Triple | Estado en v0.1.0 |
| --- | --- | --- |
| Linux `x86-64` | `x86_64-unknown-linux-gnu` | **Verificada** (compilador, runtime, enlazado ELF y suite completa) |
| Windows `x86-64` | `x86_64-pc-windows-msvc` | Pendiente de verificación nativa dedicada |
| macOS `ARM64` | `aarch64-apple-darwin` | Pendiente de verificación nativa dedicada |

Conforme a las reglas de ingeniería del proyecto, ninguna plataforma se declara
compatible hasta verificar el compilador, el runtime y el enlazador nativo en el
sistema operativo correspondiente.

---

## 2. Instalación desde el paquete binario (`.tar.gz`)

### Paso 1: Descargar y verificar la suma SHA-256

Coloca `pyzen-v0.1.0-x86_64-unknown-linux-gnu.tar.gz` y su archivo
`pyzen-v0.1.0-x86_64-unknown-linux-gnu.tar.gz.sha256` en el mismo directorio y
comprueba la integridad criptográfica antes de extraer:

```bash
sha256sum -c pyzen-v0.1.0-x86_64-unknown-linux-gnu.tar.gz.sha256
```

Debe mostrar:

```text
pyzen-v0.1.0-x86_64-unknown-linux-gnu.tar.gz: La suma coincide (OK)
```

### Paso 2: Extraer e instalar

```bash
tar -xzf pyzen-v0.1.0-x86_64-unknown-linux-gnu.tar.gz
cd pyzen-v0.1.0-x86_64-unknown-linux-gnu

# Instalación en el perfil del usuario (~/.local) + extensión de VS Code:
./install.sh --install-vscode
```

El instalador:

1. Verifica automáticamente el manifiesto interno `MANIFEST.sha256` de todos los
   archivos del paquete antes de copiar nada (puedes ejecutar solo esta
   comprobación con `./install.sh --verify`).
2. Instala:
   - `~/.local/bin/pyzen` — ejecutable del compilador y gestor de proyectos.
   - `~/.local/lib/pyzen/libpyzen_runtime.a` — runtime nativo y biblioteca
     estándar (descubierto automáticamente por `pyzen` respecto a su propia
     ubicación, sin variables de entorno obligatorias).
   - `~/.local/share/pyzen/` — ejemplos, notas de versión, integraciones de
     editor y script `uninstall.sh`.
3. Si pasaste `--install-vscode`, instala la extensión en
   `~/.vscode/extensions/moralensdev.pyzen-0.1.0/`.
4. Ejecuta `pyzen doctor` para confirmar que Cranelift, el runtime y el
   enlazador `cc` producen y ejecutan un binario nativo real en tu máquina.

Para instalar en otro prefijo (por ejemplo `/opt/pyzen` o `/usr/local`):

```bash
./install.sh --prefix /opt/pyzen
```

### Paso 3: Configurar `PATH` (si aún no incluye `~/.local/bin`)

```bash
export PATH="$HOME/.local/bin:$PATH"
```

Añade esa línea a `~/.bashrc` o `~/.zshrc` para que sea permanente y verifica:

```bash
pyzen --version
pyzen doctor
```

---

## 3. Primer programa tras instalar

```bash
pyzen new hola_pyzen
cd hola_pyzen
pyzen check
pyzen test
pyzen build
./build/hola_pyzen
```

También puedes probar el proyecto multimódulo incluido en la distribución:

```bash
cp -R ~/.local/share/pyzen/examples/projects/calculadora /tmp/calculadora
cd /tmp/calculadora
pyzen test
pyzen run
```

---

## 4. Integración con editores desde el paquete instalado

- **VS Code:** si no usaste `--install-vscode` al instalar, vuelve a ejecutar
  `./install.sh --install-vscode` y recarga la ventana de VS Code.
- **PyCharm:** cierra PyCharm y ejecuta:
  ```bash
  ~/.local/share/pyzen/editors/pycharm-pyzen/install.sh
  ```

---

## 5. Instrucciones de actualización

Para actualizar desde una versión previa de Pyzen a una nueva versión:

1. Descarga el nuevo `.tar.gz` y su `.tar.gz.sha256`.
2. Verifica la integridad con `sha256sum -c <archivo>.tar.gz.sha256`.
3. Extrae el paquete y ejecuta `./install.sh` con el mismo `--prefix` (por
   defecto `~/.local`) y `--install-vscode` si utilizas VS Code:
   ```bash
   tar -xzf pyzen-v<nueva>-x86_64-unknown-linux-gnu.tar.gz
   cd pyzen-v<nueva>-x86_64-unknown-linux-gnu
   ./install.sh --install-vscode
   ```
4. El instalador detecta la versión anterior, limpia los directorios exclusivos
   `<prefijo>/lib/pyzen/`, `<prefijo>/share/pyzen/` y las carpetas anteriores
   `moralensdev.pyzen-*` de VS Code para no dejar archivos huérfanos, instala
   los artefactos nuevos de forma atómica y ejecuta `pyzen doctor`.
5. En tus proyectos existentes, ejecuta `pyzen clean && pyzen test` para
   regenerar los artefactos nativos con la nueva versión del compilador.

---

## 6. Desinstalación

En cualquier momento puedes eliminar Pyzen limpiamente (sin afectar otros
binarios de `~/.local/bin` ni bibliotecas de `~/.local/lib`):

```bash
~/.local/share/pyzen/uninstall.sh
```

Si instalaste en un prefijo personalizado:

```bash
/opt/pyzen/share/pyzen/uninstall.sh --prefix /opt/pyzen
```

---

## 7. Compilación y empaquetado desde el código fuente

Para desarrolladores o mantenedores que deseen generar el paquete `.tar.gz` y
sus sumas `SHA-256` desde el repositorio fuente:

```bash
# Requiere Rust 1.99.1 (fijado en rust-toolchain.toml) y gcc/clang
./scripts/package-release.sh

# Ejecutar la prueba automatizada de distribución en un entorno limpio:
./scripts/test-dist.sh
```

Los artefactos verificados se depositan en `dist/`.
