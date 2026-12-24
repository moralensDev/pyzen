# Guía de Visual Studio Code para Pyzen

**Versión de la extensión:** 0.1.0  
**Ubicación en el repositorio:** `editors/vscode-pyzen/`

La extensión oficial de Pyzen para VS Code está escrita en JavaScript puro sin
dependencias externas de Node ni de Python: se comunica directamente con el
ejecutable `pyzen` mediante su interfaz estable de diagnósticos JSON RFC 8259.

---

## 1. Requisitos previos

- **Visual Studio Code** `1.85.0` o superior.
- El compilador **`pyzen`** instalado (véase la
  [Guía de instalación](installation.md)) y accesible en tu `PATH` o configurado
  mediante `pyzen.compilerPath`.

---

## 2. Instalación de la extensión

### Opción A: Desde el paquete binario de distribución (recomendada)

Al instalar o actualizar Pyzen desde el paquete `.tar.gz`, pasa la bandera
`--install-vscode`:

```bash
./install.sh --install-vscode
```

Esto instala la extensión en `~/.vscode/extensions/moralensdev.pyzen-0.1.0/`
(eliminando versiones anteriores automáticamente al actualizar). Reinicia
VS Code o ejecuta `Developer: Reload Window`.

### Opción B: Desde el repositorio fuente (enlace simbólico)

Si trabajas directamente sobre una copia clonada del repositorio:

```bash
mkdir -p ~/.vscode/extensions
ln -sfn "$PWD/editors/vscode-pyzen" ~/.vscode/extensions/moralensdev.pyzen-0.1.0
```

### Opción C: Modo desarrollo de extensiones (`F5`)

1. Abre la carpeta `editors/vscode-pyzen` en VS Code.
2. Pulsa `F5` para abrir una ventana `[Extension Development Host]` con la
   extensión activa.

---

## 3. Configuración (`settings.json`)

Abre `Settings` (`Ctrl+,`) y busca **Pyzen**, o edita tu `settings.json`:

```json
{
  "pyzen.compilerPath": "pyzen",
  "pyzen.diagnostics.enabled": true,
  "pyzen.diagnostics.onOpen": true,
  "pyzen.diagnostics.onSave": true
}
```

| Ajuste | Valor por defecto | Descripción |
| --- | --- | --- |
| `pyzen.compilerPath` | `"pyzen"` | Comando o ruta absoluta al binario `pyzen` (por ejemplo `"/home/usuario/.local/bin/pyzen"` si VS Code no hereda el `PATH` de tu terminal). |
| `pyzen.diagnostics.enabled` | `true` | Activa la verificación estática con `pyzen check --format json`. |
| `pyzen.diagnostics.onOpen` | `true` | Analiza cada archivo `.pyzen` automáticamente al abrirlo. |
| `pyzen.diagnostics.onSave` | `true` | Analiza el archivo (y su grafo de módulos) cada vez que guardas (`Ctrl+S`). |

---

## 4. Funcionalidades disponibles en el editor

### 4.1. Resaltado de sintaxis y edición

- Reconocimiento automático de todos los archivos `.pyzen`.
- Gramática TextMate alineada con `docs/grammar.md` (palabras clave, tipos
  primitivos y colecciones, las 39 funciones de la biblioteca estándar, `self`,
  declaraciones `class`/`def`, literales numéricos en bases `10`/`16`/`8`/`2` y
  escapes de cadena).
- Comentarios de línea con `Ctrl+/`, cierre automático de pares `()`, `[]`,
  `""`, `''` e indentación automática tras `:`.

### 4.2. Diagnósticos estáticos y soporte multimódulo

Al abrir o guardar un archivo `.pyzen` (o al ejecutar `Pyzen: Check`), la
extensión detecta automáticamente la raíz del proyecto buscando `pyzen.toml`
hacia arriba e invoca `pyzen check --format json`:

- Los errores y advertencias (`E0301`, `E0320`, `E2013`, `W2001`, ...) aparecen
  subrayados en la línea y columna exactas y en el panel **Problems**
  (`Ctrl+Shift+M`), incluyendo las sugerencias `Ayuda:` del compilador y las
  etiquetas secundarias como enlaces navegables en *Related Information*.
- **Proyectos multimódulo:** si editas `src/main.pyzen` e importa un módulo
  `src/util.pyzen` con un error de tipos, el diagnóstico se asigna a
  `src/util.pyzen` (sin manchar `src/main.pyzen`) y se limpia automáticamente en
  cuanto el error se corrige.

### 4.3. Comandos integrados (Paleta de comandos y menú contextual)

Abre la paleta de comandos (`Ctrl+Shift+P`) o haz clic derecho dentro de un
archivo `.pyzen`:

- **`Pyzen: Check`** (`pyzen.checkFile`): ejecuta el verificador estático bajo
  demanda.
- **`Pyzen: Build`** (`pyzen.buildFile`): compila el archivo o proyecto en la
  terminal integrada `Pyzen`.
- **`Pyzen: Run`** (`pyzen.runFile`): compila y ejecuta el programa en la
  terminal integrada `Pyzen` (compatible con `input()`).
- **`Pyzen: Test Project`** (`pyzen.testProject`): ejecuta `pyzen test` en la
  raíz del proyecto (`pyzen.toml`).

### 4.4. Navegación, ayuda contextual y formateo

- **Ir a definición (`F12`):** salta a la declaración de clases, funciones,
  métodos, campos y variables definidas en el documento actual.
- **Ayuda contextual (Hover):** coloca el cursor sobre funciones incorporadas
  (`print`, `len`, `range`, `list_push`, `assert_true`, ...), palabras clave
  (`class`, `def`, `self`, `for`, `import`) o tipos para ver su firma y resumen.
- **Esquema del documento (`Outline` / `Ctrl+Shift+O`):** lista las clases,
  funciones, campos y variables del archivo.
- **Formateo básico (`Format Document` / `Shift+Alt+F`):** elimina espacios en
  blanco sobrantes al final de cada línea y normaliza un único salto de línea
  final sin alterar tu indentación.

---

## 5. Solución de problemas frecuentes

- **Aviso «No se encontró el compilador `pyzen`»:** cuando VS Code se abre desde
  el lanzador gráfico del escritorio, a veces no carga `~/.bashrc`. Pulsa
  **Abrir configuración** en la notificación y escribe la ruta absoluta en
  `pyzen.compilerPath` (por ejemplo `"/home/tu_usuario/.local/bin/pyzen"`).
- **Los errores no se actualizan mientras escribo sin guardar:** Pyzen 0.1 aún
  no incluye un servidor LSP en vivo; guarda el archivo (`Ctrl+S`) o ejecuta
  `Pyzen: Check` para refrescar los diagnósticos.

---

## 6. Limitaciones actuales y alternativa para PyCharm

- En 0.1 no hay autocompletado ni navegación `F12` entre archivos distintos
  (previstos junto con el futuro servidor LSP).
- Si además utilizas **PyCharm**, consulta la guía específica del bundle
  TextMate y External Tools en
  [../editors/pycharm-pyzen/README.md](../editors/pycharm-pyzen/README.md).
