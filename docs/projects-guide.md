# Guía de proyectos en Pyzen

**Versión:** 0.1.0

Esta guía explica paso a paso cómo crear, organizar, compilar, ejecutar, probar
y mantener programas en Pyzen, desde un script de un solo archivo hasta un
proyecto multimódulo con dependencias locales y bloqueo determinista
`pyzen.lock`.

---

## 1. Archivos sueltos frente a proyectos con `pyzen.toml`

Pyzen admite dos modos de trabajo:

1. **Archivo suelto (`script.pyzen`):** ideal para experimentos rápidos o
   herramientas pequeñas.
   ```bash
   pyzen check script.pyzen
   pyzen run script.pyzen
   pyzen build script.pyzen -o mi_binario
   ```
2. **Proyecto estructurado (`pyzen.toml`):** recomendado para cualquier
   aplicación o biblioteca real, con punto de entrada configurable, múltiples
   módulos en `src/`, batería de pruebas en `tests/`, dependencias locales con
   SemVer, archivo `pyzen.lock` y caché de compilación incremental.

---

## 2. Crear un proyecto nuevo (`pyzen new`)

```bash
pyzen new inventario
cd inventario
```

Árbol generado automáticamente:

```text
inventario/
├── .gitignore              # Ignora /build/
├── pyzen.toml              # Manifiesto del proyecto
├── src/
│   └── main.pyzen          # Punto de entrada principal
└── tests/
    └── smoke_test.pyzen    # Primera prueba ejecutable
```

Comprueba todo el ciclo de inmediato:

```bash
pyzen check          # Verifica sintaxis, tipos e IR sin generar binario
pyzen test           # Compila y ejecuta todas las pruebas de tests/
pyzen run            # Compila y ejecuta el proyecto al vuelo
pyzen build          # Genera el ejecutable nativo en ./build/inventario
./build/inventario   # Ejecuta el binario nativo directamente (sin pyzen ni Python)
```

---

## 3. Anatomía de `pyzen.toml`

```toml
[project]
name = "inventario"
version = "0.1.0"
entry = "src/main.pyzen"

[build]
# 0 = sin optimizaciones (compilación rápida / depuración)
# 1 = optimizaciones conservadoras de IR y Cranelift (recomendado)
optimization = 1

[dependencies]
# Forma abreviada: ruta local relativa al directorio del proyecto
# formato = "../libs/formato"

# Forma completa: ruta local + requisito SemVer MAYOR.MENOR.PARCHE exacto
# matematicas = { path = "../libs/matematicas", version = "0.1.0" }
```

Reglas del manifiesto:

- `version` debe seguir formato SemVer estricto `MAYOR.MENOR.PARCHE` (`0.1.0`).
- `entry` indica el módulo raíz relativo a la carpeta del proyecto.
- Las opciones `-O0` o `-O1` pasadas en la terminal tienen prioridad sobre
  `[build].optimization`.

---

## 4. Organizar varios módulos y clases en `src/`

Cualquier archivo `.pyzen` dentro de `src/` (o subdirectorios `src/<paquete>/`)
se importa por su ruta lógica punteada:

```text
inventario/
├── pyzen.toml
└── src/
    ├── main.pyzen
    ├── modelos.pyzen
    └── reportes/
        └── tabla.pyzen
```

`src/modelos.pyzen`:

```python
# Privado al módulo modelos (prefijo _)
_IVA_PORCENTAJE: int = 18

class Producto:
    nombre: str
    precio_neto: int

    def __init__(self, nombre: str, precio_neto: int) -> None:
        self.nombre = nombre
        self.precio_neto = precio_neto

    def precio_con_iva(self) -> int:
        return self.precio_neto + (self.precio_neto * _IVA_PORCENTAJE) // 100
```

`src/reportes/tabla.pyzen`:

```python
from modelos import Producto

def linea_producto(p: Producto) -> str:
    return p.nombre + " -> $" + str(p.precio_con_iva())
```

`src/main.pyzen`:

```python
from modelos import Producto
import reportes.tabla as tabla

teclado: Producto = Producto("Teclado mecánico", 100)
print(tabla.linea_producto(teclado))
```

Reglas de diseño multimódulo (detalladas en [modules.md](modules.md)):

- **Sin ciclos (`E2010`):** el grafo de importaciones debe ser acíclico (DAG).
- **Privacidad explícita (`E2011`):** toda constante, función, clase, campo o
  método cuyo nombre empieza por `_` solo es accesible desde su propio módulo.
- **Sin `import *` ni rutas relativas con punto (`E1007`):** cada símbolo
  importado es trazable a simple vista.

---

## 5. Dependencias locales y `pyzen.lock`

Para compartir código entre proyectos locales:

1. Crea una biblioteca con `pyzen new ../mi_lib`.
2. Declárala en `[dependencies]` de tu aplicación:
   ```toml
   [dependencies]
   mi_lib = { path = "../mi_lib", version = "0.1.0" }
   ```
3. Impórtala en tu código con `import mi_lib` (que resuelve al `entry` de
   `mi_lib`) o `import mi_lib.submodulo` (para módulos adicionales en
   `../mi_lib/src/submodulo.pyzen`).
4. Al ejecutar `pyzen check`, `pyzen build` o `pyzen test`, el compilador valida
   que la versión coincida (`E2012`) y genera o actualiza `pyzen.lock` con un
   hash determinista `fnv1a64` de los fuentes de cada dependencia. **Versiona
   `pyzen.lock` en Git** para mantener trazabilidad exacta.

Puedes estudiar un ejemplo completo en el repositorio
(`examples/projects/calculadora/`) o en
`<prefijo>/share/pyzen/examples/projects/calculadora/` tras instalar el paquete.

---

## 6. Escribir y ejecutar pruebas (`pyzen test`)

`pyzen test` descubre y ejecuta como binarios nativos todos los archivos dentro
de `tests/` (y cualquier archivo `test_*.pyzen` o `*_test.pyzen`). Los archivos
en `tests/` pueden importar los módulos de `src/` directamente:

`tests/modelos_test.pyzen`:

```python
from modelos import Producto

p: Producto = Producto("Mouse", 50)
assert_true(p.precio_con_iva() == 59, "50 + 18% debe ser 59")
```

Ejecución:

```bash
# Ejecutar toda la suite del proyecto
pyzen test

# Ejecutar un único archivo de prueba
pyzen test tests/modelos_test.pyzen
```

Si una aserción `assert_true` falla, el binario reporta `E6006` con el mensaje,
archivo, línea y columna exactos, y `pyzen test` termina con código `1`.

---

## 7. Compilación incremental, inspección y limpieza

- **Compilación incremental automática:** `pyzen build` guarda una huella de
  todos los módulos cargados, manifiestos y nivel de optimización en
  `build/.pyzen-cache`. Si nada cambió, responde de inmediato
  `Compilado (sin cambios): build/<nombre>`.
- **Inspección de la IR:** `pyzen check --emit-ir -O0` y `pyzen check --emit-ir -O1`
  imprimen la representación intermedia antes y después del optimizador.
- **Limpieza segura:** `pyzen clean` elimina `build/` únicamente tras comprobar
  el marcador `.pyzen-artifacts` o `pyzen.toml`, evitando borrar directorios
  ajenos por accidente.
