# Sistema de módulos y proyectos de Pyzen

**Estado:** implementado y verificado de extremo a extremo en `pyzen-ast`,
`pyzen-parser`, `pyzen-sema`, `pyzen-ir`, `pyzen-codegen` y `pyzen-cli`
(Fase 12).

Pyzen permite estructurar programas reales en múltiples archivos `.pyzen`,
paquetes con subdirectorios y dependencias locales reproducibles declaradas en
`pyzen.toml`, compilándolos a un único ejecutable nativo autónomo sin depender
de Python.

---

## 1. Sintaxis de importación

Todas las importaciones deben declararse en el **nivel superior** del módulo (no
se admiten importaciones anidadas dentro de funciones, condicionales ni bucles;
producen `E1007`).

### 1.1. `import` de módulo o submódulo

```python
import texto
import geometria.circulo
import geometria.circulo as circ
```

- `import texto` enlaza el identificador `texto` al módulo `texto.pyzen` y
  permite acceder a sus funciones y constantes públicas mediante notación
  calificada (`texto.formatear(...)`, `texto.PREFIJO`).
- `import geometria.circulo` habilita las referencias calificadas completas
  `geometria.circulo.area_aproximada(5)` y reserva la raíz `geometria` frente a
  colisiones con variables o funciones locales, permitiendo coexistir con otros
  submódulos hermanos (`import geometria.rectangulo`).
- `import geometria.circulo as circ` enlaza únicamente el alias local `circ`
  (`circ.area_aproximada(5)`).

### 1.2. `from ... import ...`

```python
from texto import formatear, PREFIJO
from geometria.circulo import area_aproximada as area
from geometria.circulo import (
    ESCALA_PI,
    area_aproximada as area_circulo,
)
```

- Importa funciones o variables de nivel de módulo directamente al espacio de
  nombres local (con alias `as` opcional y listas multilínea entre paréntesis).
- Si un nombre solicitado no existe en el módulo destino, se emite `E2001`.
- Si el nombre local resultante colisiona con otra importación, variable o
  función del mismo módulo, se emite `E2002`.

### 1.3. Construcciones rechazadas explícitamente (`E1007`)

Para preservar la trazabilidad estática y evitar contaminación implícita de
espacios de nombres, Pyzen rechaza:

- Importaciones con comodín: `from modulo import *` (`E1007`).
- Importaciones relativas con puntos iniciales: `from .sub import x` (`E1007`).
- Importaciones múltiples en una sola cláusula `import a, b` (`E1007`; usa una
  línea `import` por módulo).
- Importaciones dentro de bloques indentados (`def`, `if`, `while`, `for`).

---

## 2. Resolución determinista de rutas

Dada una ruta lógica punteada `a.b`, `FileSystemResolver` busca en orden
estricto y sin consultar variables globales del sistema ni instalaciones de
Python:

1. **Raíz de fuentes del proyecto actual:**
   - En un proyecto con `pyzen.toml` cuyo punto de entrada es `src/main.pyzen`,
     la raíz primaria es `<proyecto>/src/`, por lo que `import a.b` resuelve a
     `<proyecto>/src/a/b.pyzen`.
   - En un script suelto `ruta/script.pyzen` fuera de un proyecto, la raíz
     primaria es `ruta/`, por lo que `import a.b` resuelve a `ruta/a/b.pyzen`.
2. **Dependencias locales declaradas en `[dependencies]` (`pyzen.toml`):**
   - `import mi_dep` resuelve al archivo `entry` declarado en
     `<ruta_dep>/pyzen.toml` (por defecto `<ruta_dep>/src/main.pyzen`).
   - `import mi_dep.sub` resuelve a `<ruta_dep>/src/sub.pyzen`.
   - Dentro de los archivos de `mi_dep`, las importaciones internas a sus
     propios submódulos (`from constantes import FACTOR`) se resuelven dentro de
     `<ruta_dep>/src/` bajo el identificador canónico `mi_dep.constantes`,
     aislándolas de módulos homónimos del proyecto consumidor.

Si el módulo no existe en ninguna ruta candidata, el compilador emite
`E2009_MODULE_NOT_FOUND` enumerando las rutas inspeccionadas.

---

## 3. Ciclos de importación y orden de inicialización

- El grafo de módulos debe ser un **DAG** (grafo acíclico dirigido).
- `pyzen-sema` recorre las dependencias mediante búsqueda en profundidad (DFS).
  Si detecta cualquier ciclo (`a -> b -> a` o `main -> a -> main`), emite
  `E2010_CIRCULAR_IMPORT` indicando la cadena exacta del ciclo.
- En tiempo de ejecución, el código de nivel superior de cada módulo importado
  se ejecuta **exactamente una vez en orden topológico** (primero las hojas sin
  dependencias y al final el módulo de entrada).

---

## 4. Visibilidad y reglas de inmutabilidad externa

1. **Privacidad por prefijo `_` (`E2011_PRIVATE_SYMBOL`):**
   - Toda función o variable global cuyo nombre comience por `_` (por ejemplo,
     `def _auxiliar(...)` o `_SECRETO: int = 42`) es **privada** a su módulo de
     definición.
   - Intentar importarla (`from m import _SECRETO`) o acceder a ella mediante
     calificación (`m._SECRETO` o `m._auxiliar()`) desde otro módulo produce
     `E2011`.
2. **Variables importadas de solo lectura fuera de su módulo:**
   - Las variables globales importadas (`from m import CONST` o `m.CONST`) solo
     pueden leerse desde módulos externos.
   - Asignar `CONST = ...` dentro de otro módulo crea o modifica una variable
     local/propia (o produce `E2002` si colisiona en el nivel superior con el
     símbolo importado), y `m.CONST = ...` es rechazado sintácticamente
     (`E1006`).
3. **Sin reexportación implícita:**
   - Los símbolos que un módulo `b` importa de `c` no quedan reexportados
     automáticamente al hacer `import b` desde `a`. Cada módulo solo exporta sus
     propias definiciones públicas.

---

## 5. Formato de `pyzen.toml`, SemVer y `pyzen.lock`

### 5.1. Manifiesto `pyzen.toml`

```toml
[project]
name = "app_principal"
version = "0.1.0"
entry = "src/main.pyzen"

[build]
optimization = 1

[dependencies]
utilidades = "../utilidades"
matematicas = { path = "../lib_matematicas", version = "0.1.0" }
```

- `project.version` y `dependencies.<nombre>.version` exigen formato **SemVer**
  `MAYOR.MENOR.PARCHE` (`0.1.0`, `1.2.3`, admitiendo sufijos opcionales `-alpha`
  o `+meta`). Una versión mal formada produce `E2012_DEPENDENCY_ERROR`.
- Cuando una dependencia especifica `version = "X.Y.Z"`, Pyzen verifica que el
  `pyzen.toml` de la dependencia declare exactamente esa versión; cualquier
  discrepancia, ruta inexistente o ciclo entre paquetes produce `E2012`.

### 5.2. Archivo de bloqueo `pyzen.lock`

Cuando un proyecto declara `[dependencies]`, `pyzen` genera y mantiene
sincronizado un archivo determinista `pyzen.lock` con suma de verificación
FNV-1a de 64 bits sobre las fuentes `.pyzen` de cada paquete:

```toml
# Archivo de bloqueo generado automáticamente por Pyzen (Fase 12).
lock_version = 1

[root]
name = "app_principal"
version = "0.1.0"

[[package]]
name = "matematicas"
version = "0.1.0"
path = "../lib_matematicas"
checksum = "fnv1a64:..."
```

---

## 6. Compilación incremental (`build/.pyzen-cache`)

`pyzen build` calcula una huella digital determinista (`fnv1a64`) que cubre:

- La versión del compilador `pyzen`.
- El nivel de optimización efectivo (`-O0` frente a `-O1`) y el modo de salida
  (ejecutable frente a `--emit-obj`) junto con la ruta destino.
- El contenido íntegro del módulo de entrada, de **todos los módulos `.pyzen`
  cargados transitivamente**, de `pyzen.toml` y de `pyzen.lock`.

Si el artefacto de salida ya existe en disco y la huella coincide con
`build/.pyzen-cache`, `pyzen build` verifica igualmente la validez semántica del
grafo completo y omite la regeneración de código objeto y el enlazado nativo,
informando `Compilado (sin cambios): ...`. Cualquier cambio en cualquier
submódulo o dependencia local invalida automáticamente la caché y recompila el
binario.
