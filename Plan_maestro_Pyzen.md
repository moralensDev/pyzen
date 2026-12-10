# Pyzen — Plan maestro de desarrollo

**Proyecto:** Pyzen  
**Tipo:** Superset de Python con tipado estático obligatorio y compilación nativa  
**Lenguaje de implementación del compilador:** Rust  
**Backend de código máquina:** Cranelift  
**Primera plataforma objetivo:** Linux x86-64  
**Plataformas posteriores:** Windows x86-64 y macOS ARM64  
**Estado inicial:** Diseño e implementación desde cero

---

# 1. Objetivo general

Construir un lenguaje de programación que conserve la sintaxis familiar de Python, incorpore un sistema de tipos estático y genere ejecutables nativos.

El proyecto debe incluir:

1. Especificación del lenguaje.
2. Gramática formal.
3. Lexer.
4. Parser.
5. AST.
6. Sistema de tipos.
7. Análisis semántico.
8. Representación intermedia propia.
9. Optimizador.
10. Backend Cranelift.
11. Generación de archivos objeto.
12. Enlazado de ejecutables.
13. Runtime.
14. Biblioteca estándar inicial.
15. Interfaz de línea de comandos.
16. Gestor de proyectos.
17. Sistema de pruebas.
18. Documentación.
19. Integración con VS Code.
20. Preparación para una futura integración con PyCharm.

No se considerará terminado el proyecto por el mero hecho de que compile algunos ejemplos. Debe ser posible instalarlo, crear proyectos, compilar programas, ejecutarlos, recibir errores comprensibles y desarrollar software con él.

# 2. Reglas obligatorias del proyecto

## 2.1. Sintaxis

Conservar la sintaxis de Python para todas las construcciones que admita Pyzen.

Ejemplo:

```python
def sumar(a: int, b: int) -> int:
    return a + b


resultado: int = sumar(10, 20)
print(resultado)
```

No introducir palabras clave nuevas cuando pueda utilizarse una construcción existente de Python.

Las anotaciones de tipos se interpretarán como requisitos estáticos del lenguaje.

## 2.2. Tipado

Implementar un sistema de tipos estático.

El compilador debe detectar incompatibilidades antes de generar el ejecutable.

Reglas iniciales:

- Los parámetros de funciones deben tener tipos explícitos.
- Las funciones deben declarar el tipo de retorno.
- Las variables pueden tener una anotación explícita o un tipo inferido.
- Las asignaciones deben respetar el tipo establecido.
- Las expresiones deben respetar las reglas de tipos.
- Los retornos deben coincidir con la firma de la función.
- Las conversiones de tipos deben ser explícitas cuando corresponda.
- No se permitirá el uso implícito de valores de tipo desconocido.
- No se permitirá la modificación arbitraria del tipo de una variable.
- Las rutas de ejecución deberán cumplir las reglas de retorno.
- Los errores de tipos deben impedir la generación del ejecutable.

No implementar una falsa seguridad estática que se limite a comprobar las anotaciones sin verificar las operaciones reales.

## 2.3. Compilación

El proceso de compilación deberá ser:

```text
Archivo .pyzen
    ↓
Análisis léxico
    ↓
Análisis sintáctico
    ↓
AST
    ↓
Análisis semántico
    ↓
Comprobación de tipos
    ↓
IR propia
    ↓
Optimizaciones
    ↓
IR de Cranelift
    ↓
Archivo objeto nativo
    ↓
Enlazado con el runtime
    ↓
Ejecutable nativo
```

El ejecutable final no deberá necesitar una instalación de Python ni un intérprete de Python para ejecutar el código compilado.

Podrá necesitar bibliotecas del sistema operativo o componentes del runtime de Pyzen, según el modelo de distribución que se implemente.

## 2.4. Calidad

Todo el código del compilador debe seguir buenas prácticas de Rust.

Requisitos:

- Formateo con `rustfmt`.
- Análisis estático con Clippy.
- Pruebas unitarias.
- Pruebas de integración.
- Pruebas de regresión.
- Documentación de módulos y APIs públicas.
- Errores estructurados.
- Manejo de errores mediante `Result` cuando corresponda.
- Evitar `unwrap()` y `expect()` en rutas de ejecución que procesen entradas no confiables.
- No utilizar `unsafe` salvo que sea imprescindible y esté justificado.
- Mantener dependencias actualizadas y compatibles.
- Ejecutar las comprobaciones de calidad antes de cerrar cada fase.

---

# 3. Arquitectura del repositorio

Organizar el proyecto como un workspace de Cargo.

Estructura inicial propuesta:

```text
pyzen/
├── Cargo.toml
├── Cargo.lock
├── rust-toolchain.toml
├── README.md
├── LICENSE
├── CONTRIBUTING.md
├── CHANGELOG.md
├── .gitignore
│
├── docs/
│   ├── language-spec.md
│   ├── grammar.md
│   ├── type-system.md
│   ├── compiler-architecture.md
│   ├── memory-model.md
│   ├── runtime.md
│   ├── diagnostics.md
│   ├── roadmap.md
│   └── editor-support.md
│
├── crates/
│   ├── pyzen-source/
│   ├── pyzen-diagnostics/
│   ├── pyzen-lexer/
│   ├── pyzen-parser/
│   ├── pyzen-ast/
│   ├── pyzen-sema/
│   ├── pyzen-types/
│   ├── pyzen-ir/
│   ├── pyzen-optimizer/
│   ├── pyzen-codegen/
│   ├── pyzen-linker/
│   ├── pyzen-runtime/
│   ├── pyzen-stdlib/
│   ├── pyzen-compiler/
│   ├── pyzen-cli/
│   └── pyzen-project/
│
├── editors/
│   └── vscode-pyzen/
│
├── examples/
│   ├── hello_world.pyzen
│   ├── arithmetic.pyzen
│   ├── functions.pyzen
│   ├── lists.pyzen
│   └── classes.pyzen
│
├── tests/
│   ├── lexer/
│   ├── parser/
│   ├── typecheck/
│   ├── codegen/
│   ├── integration/
│   └── diagnostics/
│
└── scripts/
    ├── build.sh
    └── test.sh
```

La estructura es una propuesta inicial, no una obligación de crear todos los directorios vacíos desde el primer día.

Cada crate debe tener una responsabilidad concreta.

No duplicar implementaciones entre crates ni crear abstracciones innecesarias.

El agente podrá ajustar la organización si existe una justificación arquitectónica documentada.

---

# 4. Fase 0 — Especificación del lenguaje

## Objetivo

Definir exactamente qué lenguaje vamos a implementar antes de desarrollar sus componentes principales.

## Tareas

1. Estudiar la sintaxis de Python que se conservará.
2. Definir las construcciones admitidas en la primera versión.
3. Documentar las diferencias semánticas respecto de Python.
4. Definir las reglas de tipos.
5. Definir el comportamiento de las funciones.
6. Definir el modelo de variables y ámbitos.
7. Definir las reglas de retorno.
8. Definir el comportamiento de las excepciones.
9. Definir el modelo de memoria inicial.
10. Escribir la gramática formal.
11. Crear ejemplos válidos e inválidos.
12. Definir los objetivos de compatibilidad.

## Alcance de la primera versión

Implementar inicialmente:

- Literales enteros, flotantes, booleanos y cadenas.
- Variables y asignaciones.
- Operadores aritméticos.
- Operadores de comparación.
- Operadores booleanos.
- Condicionales `if`, `elif` y `else`.
- Bucles `while`.
- Bucles `for` sobre las colecciones admitidas.
- Funciones.
- Parámetros tipados.
- Tipos de retorno.
- Listas homogéneas.
- Tuplas.
- Cadenas.
- Funciones incorporadas.
- Entrada y salida básica.
- Importaciones entre módulos propios, cuando se haya definido su sistema de módulos.

Añadir las clases, herencia, protocolos, genéricos, decoradores y otras características avanzadas en fases posteriores.

No declarar compatible una construcción hasta que exista una implementación y una prueba que lo demuestre.

## Criterios de aceptación

- Existe una especificación escrita.
- Existe una gramática documentada.
- Cada construcción admitida tiene ejemplos.
- Las restricciones de tipos están documentadas.
- Las características excluidas están identificadas.
- No hay contradicciones conocidas entre la gramática y los ejemplos.

No avanzar al desarrollo completo del parser hasta disponer de esta base.

---

# 5. Fase 1 — Crear el workspace de Rust

## Objetivo

Preparar una base de código compilable y comprobable.

## Tareas

1. Crear el workspace de Cargo.
2. Definir las dependencias.
3. Configurar el perfil de desarrollo.
4. Configurar el perfil de publicación.
5. Añadir comprobaciones de calidad.
6. Crear la estructura inicial de los crates.
7. Configurar integración continua.
8. Crear un comando de pruebas reproducible.
9. Documentar la instalación de las herramientas necesarias.

## Criterios de aceptación

- `cargo build --workspace` termina correctamente.
- `cargo test --workspace` termina correctamente.
- `cargo fmt --all -- --check` termina correctamente.
- `cargo clippy --workspace --all-targets` no presenta errores bloqueantes.
- La integración continua ejecuta las mismas comprobaciones.
- Las instrucciones de instalación funcionan en un entorno limpio.

No añadir todavía un backend complejo ni implementar el lenguaje completo.

---

# 6. Fase 2 — Sistema de diagnósticos

## Objetivo

Construir un sistema común para comunicar errores en todas las fases.

Cada diagnóstico debe poder incluir:

- Código identificador.
- Categoría.
- Mensaje.
- Archivo.
- Línea.
- Columna.
- Rango del texto.
- Sugerencia de corrección, cuando sea posible.

Ejemplo:

```text
error[E0301]: tipo incompatible en la asignación

  --> main.pyzen:4:1
   |
 4 | edad: int = "veinte"
   |             ^^^^^^^^ se esperaba int, se recibió str
   |
   = ayuda: proporciona un valor entero o cambia el tipo declarado
```

## Tareas

1. Crear una representación de archivos fuente.
2. Mantener las posiciones originales del código.
3. Crear tipos para errores y advertencias.
4. Implementar la presentación en terminal.
5. Definir códigos de error estables.
6. Permitir que el editor reciba diagnósticos estructurados.

## Criterios de aceptación

- Los errores identifican el lugar correcto.
- Los mensajes no dependen de pánicos internos.
- Los diagnósticos pueden comprobarse mediante pruebas.
- El formato puede ampliarse sin cambiar todos los crates.

---

# 7. Fase 3 — Lexer

## Objetivo

Convertir el texto fuente en tokens.

## Tareas

1. Implementar la lectura del código fuente.
2. Reconocer identificadores.
3. Reconocer palabras clave.
4. Reconocer literales.
5. Reconocer operadores.
6. Reconocer delimitadores.
7. Reconocer comentarios.
8. Gestionar saltos de línea.
9. Implementar la lógica de indentación.
10. Detectar indentaciones inválidas.
11. Mantener las posiciones de los tokens.
12. Gestionar cadenas y errores léxicos.

La indentación debe ser parte de la sintaxis, no una transformación improvisada que pueda alterar el significado del programa.

## Criterios de aceptación

- Cada categoría de token tiene pruebas unitarias.
- Se detectan caracteres y literales inválidos.
- La indentación produce tokens coherentes.
- Los errores incluyen ubicación.
- Las pruebas cubren espacios, tabulaciones y saltos de línea.

---

# 8. Fase 4 — Parser y AST

## Objetivo

Transformar los tokens en un AST.

## Tareas

1. Definir los nodos del AST.
2. Implementar expresiones.
3. Implementar precedencia de operadores.
4. Implementar asignaciones.
5. Implementar declaraciones de funciones.
6. Implementar parámetros y tipos.
7. Implementar retornos.
8. Implementar condiciones.
9. Implementar bucles.
10. Implementar llamadas a funciones.
11. Implementar colecciones admitidas.
12. Implementar instrucciones de importación, según la especificación.
13. Añadir recuperación de errores sintácticos.
14. Evitar que un error en una instrucción impida diagnosticar otros errores independientes cuando sea razonable.

## Criterios de aceptación

- Los programas válidos generan AST.
- Los programas inválidos generan diagnósticos.
- La precedencia de operadores está probada.
- La indentación se interpreta correctamente.
- El parser no ejecuta código.
- Los errores no provocan cierres inesperados del compilador.

---

# 9. Fase 5 — Sistema de tipos estáticos

## Objetivo

Implementar el núcleo del lenguaje.

## Tipos iniciales

Definir al menos:

```text
int
float
bool
str
None
list[T]
tuple[T1, T2, ...]
```

La representación de tipos debe ser extensible para admitir funciones, clases, tipos opcionales y genéricos.

## Tareas

1. Crear la representación interna de los tipos.
2. Definir la igualdad de tipos.
3. Definir las reglas de compatibilidad.
4. Definir las conversiones permitidas.
5. Implementar las tablas de símbolos.
6. Implementar los ámbitos.
7. Comprobar las declaraciones de variables.
8. Comprobar las asignaciones.
9. Comprobar los operadores.
10. Comprobar las llamadas a funciones.
11. Comprobar los argumentos.
12. Comprobar los retornos.
13. Implementar la inferencia de tipos local.
14. Detectar variables no definidas.
15. Detectar usos inválidos de `None`.
16. Detectar rutas de ejecución que no devuelvan el valor requerido.
17. Impedir que tipos desconocidos se conviertan silenciosamente en valores válidos.
18. Crear pruebas positivas y negativas para cada regla.

## Ejemplo de comportamiento esperado

Código válido:

```python
def multiplicar(a: int, b: int) -> int:
    return a * b


resultado = multiplicar(5, 4)
print(resultado)
```

Código inválido:

```python
def multiplicar(a: int, b: int) -> int:
    return a * b


resultado = multiplicar("cinco", 4)
```

El compilador debe detectar el error sin ejecutar el programa.

## Criterios de aceptación

- Las incompatibilidades se detectan antes de generar código.
- La inferencia no sustituye las reglas de seguridad.
- Los tipos no pueden cambiar arbitrariamente.
- Los ámbitos locales y globales siguen las reglas documentadas.
- Las funciones tienen firmas verificables.
- Existen pruebas para errores en expresiones, asignaciones y retornos.

---

# 10. Fase 6 — Representación intermedia propia

## Objetivo

Desacoplar el frontend del backend.

La IR de Pyzen debe representar operaciones ya analizadas semánticamente.

No debe depender directamente de los nodos sintácticos de Python.

## Tareas

1. Definir módulos y funciones de IR.
2. Definir variables temporales.
3. Definir constantes.
4. Definir operaciones aritméticas.
5. Definir comparaciones.
6. Definir bloques básicos.
7. Definir saltos y bifurcaciones.
8. Definir llamadas.
9. Definir retornos.
10. Definir las reglas de representación de valores.
11. Añadir un verificador interno de la IR.
12. Implementar una representación textual para depuración.

## Criterios de aceptación

- Los programas admitidos pueden traducirse a IR.
- Las funciones tienen bloques de control válidos.
- Las referencias a variables están resueltas.
- La IR puede verificarse antes de generar código.
- Los errores internos se detectan antes de llegar al backend.

---

# 11. Fase 7 — Backend Cranelift

## Objetivo

Generar código nativo.

## Tareas

1. Seleccionar versiones compatibles de las bibliotecas Cranelift.
2. Implementar la traducción de IR de Pyzen a Cranelift.
3. Definir la representación de enteros.
4. Definir la representación de flotantes.
5. Definir la representación de booleanos.
6. Implementar las operaciones aritméticas admitidas.
7. Implementar las comparaciones.
8. Implementar el flujo de control.
9. Implementar las llamadas a funciones.
10. Implementar los retornos.
11. Gestionar la convención de llamadas.
12. Generar archivos objeto.
13. Resolver símbolos y referencias entre módulos.
14. Añadir comprobaciones de las restricciones del backend.

## Estrategia de generación

Comenzar con funciones sencillas que utilicen tipos primitivos.

No intentar implementar listas, clases, excepciones y cadenas complejas antes de que funcionen correctamente las funciones numéricas.

## Criterios de aceptación

Un programa sencillo puede recorrer todas las fases y producir un archivo objeto válido.

El backend no debe aceptar IR inválida ni ocultar errores de compilación.

---

# 12. Fase 8 — Runtime y ejecutables nativos

## Objetivo

Crear el entorno mínimo necesario para que los programas compilados funcionen.

## Tareas

1. Definir la estructura del runtime.
2. Implementar la inicialización del programa.
3. Implementar la salida por consola.
4. Implementar el manejo de cadenas.
5. Implementar los errores de ejecución.
6. Definir la estrategia de gestión de memoria.
7. Implementar las operaciones necesarias para las colecciones.
8. Integrar los componentes requeridos con el enlazador.
9. Definir qué bibliotecas deben incluirse en el ejecutable.
10. Documentar las dependencias externas.
11. Implementar el código de salida del proceso.
12. Comprobar la ejecución de programas compilados fuera del directorio del compilador.

## Decisión sobre memoria

No se adoptará automáticamente el modelo de propiedad de Rust como sintaxis del lenguaje fuente.

Rust será el lenguaje de implementación del compilador. Pyzen tendrá su propio modelo de memoria.

La primera versión debe elegir una estrategia concreta y documentarla. Para tipos primitivos podemos empezar con valores directos; para cadenas, listas y objetos necesitaremos definir la representación, el ciclo de vida y la liberación de memoria.

La elección entre conteo de referencias, recolección de basura u otro mecanismo debe basarse en el comportamiento del lenguaje y en las necesidades del runtime.

No afirmar que existe gestión segura de memoria hasta que las reglas y la implementación estén verificadas.

## Criterios de aceptación

- El programa compilado puede ejecutarse sin Python instalado.
- El ejecutable recibe argumentos del sistema operativo cuando se implemente esa capacidad.
- La salida estándar y los errores funcionan.
- El runtime no depende accidentalmente del directorio de trabajo del compilador.
- Los fallos de ejecución se gestionan de forma coherente.

---

# 13. Fase 9 — Optimizaciones

## Objetivo

Añadir optimizaciones conservadoras.

## Orden de implementación

1. Evaluación de constantes.
2. Simplificación de expresiones.
3. Eliminación de código inalcanzable.
4. Eliminación de cálculos redundantes cuando sea seguro.
5. Propagación de constantes.
6. Mejoras en la generación de código.
7. Opciones de optimización configurables.

## Criterios de aceptación

- Las optimizaciones conservan la semántica.
- Las pruebas comparan el comportamiento con y sin optimización.
- Las operaciones con posibles efectos secundarios no se eliminan incorrectamente.
- Los errores de compilación no desaparecen por activar optimizaciones.
- El modo de depuración sigue proporcionando diagnósticos útiles.

No prometer que Pyzen será más rápido que C, C++, Rust o Java sin pruebas comparativas reproducibles.

---

# 14. Fase 10 — CLI y experiencia de desarrollo

## Objetivo

Hacer que el lenguaje pueda utilizarse desde una terminal.

El ejecutable del compilador se llamará inicialmente `pyzen`.

## Comandos previstos

```bash
pyzen --version
```

Muestra la versión instalada.

```bash
pyzen check main.pyzen
```

Comprueba la sintaxis y los tipos sin generar el ejecutable final.

```bash
pyzen build main.pyzen
```

Compila el programa.

```bash
pyzen build main.pyzen -o mi_programa
```

Permite especificar el nombre del ejecutable de salida.

```bash
pyzen run main.pyzen
```

Compila y ejecuta el programa.

```bash
pyzen new mi_proyecto
```

Crea un proyecto inicial.

```bash
pyzen test
```

Ejecuta las pruebas del proyecto Pyzen.

```bash
pyzen clean
```

Elimina los archivos generados que sea seguro borrar.

```bash
pyzen doctor
```

Comprueba la instalación del compilador y las herramientas externas necesarias.

## Requisitos

- Ayuda integrada.
- Mensajes claros.
- Códigos de salida adecuados.
- Rutas relativas y absolutas.
- Opciones de depuración.
- Detección de errores de instalación.
- Documentación de cada comando.

## Criterios de aceptación

Un usuario puede crear un proyecto, compilarlo y ejecutarlo siguiendo únicamente la documentación oficial.

---

# 15. Fase 11 — Biblioteca estándar

## Objetivo

Proporcionar funcionalidades básicas sin depender de Python.

## Primera versión

Implementar o integrar de forma controlada:

- Salida por consola.
- Entrada por consola.
- Cadenas.
- Listas.
- Tuplas.
- Conversiones admitidas.
- Operaciones matemáticas básicas.
- Manejo de errores.
- Funciones de utilidad.
- Acceso básico a archivos, cuando el runtime lo permita.

## Requisitos

Todas las funciones de la biblioteca estándar deben tener firmas tipadas.

La biblioteca no debe introducir incompatibilidades ocultas con el sistema de tipos.

Cada función debe tener documentación y pruebas.

No se considerará que una biblioteca está implementada porque únicamente existan sus declaraciones.

---

# 16. Fase 12 — Sistema de módulos y proyectos

## Objetivo

Permitir programas formados por múltiples archivos.

## Tareas

1. Definir las reglas de importación.
2. Resolver las rutas de los módulos.
3. Detectar módulos inexistentes.
4. Detectar ciclos de importación y definir su comportamiento.
5. Definir la visibilidad de símbolos.
6. Crear un formato de proyecto.
7. Implementar la resolución de dependencias locales.
8. Implementar compilaciones incrementales cuando sea viable.
9. Definir la gestión de versiones.
10. Diseñar un archivo de bloqueo de dependencias.

## Archivo de proyecto de ejemplo

```toml
[project]
name = "mi_proyecto"
version = "0.1.0"
entry = "src/main.pyzen"

[build]
optimization = 0
```

La estructura exacta de este archivo deberá documentarse antes de considerarla estable.

## Criterios de aceptación

- Se pueden compilar programas con varios módulos.
- Las importaciones se resuelven de forma reproducible.
- Los errores indican el módulo de origen.
- Las dependencias inexistentes producen errores claros.
- Las pruebas cubren importaciones circulares y nombres duplicados.

---

# 17. Fase 13 — Clases y programación orientada a objetos

## Objetivo

Incorporar clases sin perder la sintaxis familiar de Python.

Ejemplo de objetivo:

```python
class Usuario:
    nombre: str
    edad: int

    def __init__(self, nombre: str, edad: int) -> None:
        self.nombre = nombre
        self.edad = edad

    def obtener_edad(self) -> int:
        return self.edad
```

Este ejemplo expresa el diseño deseado. Solo se considerará válido cuando el modelo de clases y la inicialización de objetos estén implementados y probados.

## Tareas

1. Definir la representación de clases.
2. Definir los campos.
3. Definir los métodos.
4. Definir la inicialización.
5. Definir el acceso a los miembros.
6. Definir la visibilidad.
7. Comprobar los tipos de los campos.
8. Comprobar las llamadas a métodos.
9. Definir la representación de objetos en memoria.
10. Integrar las clases con el backend.
11. Definir herencia y despacho de métodos para una fase posterior.

## Criterios de aceptación

- Los objetos se construyen correctamente.
- Los campos respetan sus tipos.
- Los métodos se comprueban estáticamente.
- Los errores de acceso a miembros se detectan antes de ejecutar.
- La memoria de los objetos se gestiona conforme al modelo definido.

---

# 18. Fase 14 — Pruebas completas y estabilidad

## Objetivo

Comprobar que el lenguaje funciona de manera coherente.

## Categorías de pruebas

### Pruebas unitarias

- Lexer.
- Parser.
- Tipos.
- Ámbitos.
- Diagnósticos.
- IR.
- Optimizaciones.
- Backend.

### Pruebas de integración

Compilar y ejecutar programas completos.

### Pruebas negativas

Verificar que el compilador rechaza programas incorrectos.

### Pruebas de regresión

Conservar los casos que anteriormente descubrieron errores.

### Pruebas diferenciales

Cuando exista un subconjunto de semántica compartida con Python, comparar los resultados de programas equivalentes bajo las mismas condiciones.

Las diferencias intencionadas deben documentarse.

### Pruebas de rendimiento

Medir por separado:

- Tiempo de compilación.
- Tiempo de ejecución.
- Memoria consumida.
- Tamaño de los ejecutables.
- Rendimiento del runtime.

No utilizar resultados de microbenchmarks como única evidencia del rendimiento general del lenguaje.

## Criterios de aceptación

- Las pruebas pasan en integración continua.
- Los errores detectados anteriormente permanecen cubiertos.
- Las pruebas negativas comprueban el código y la ubicación del diagnóstico.
- Los programas de ejemplo se compilan y ejecutan.
- No existen fallos conocidos que se oculten para hacer pasar la suite.

---

# 19. Fase 15 — Integración con VS Code

## Objetivo

Permitir que los usuarios desarrollen Pyzen desde VS Code.

## Funcionalidades

1. Resaltado de sintaxis.
2. Reconocimiento de archivos `.pyzen`.
3. Detección de errores.
4. Diagnósticos de tipos.
5. Comandos para compilar y ejecutar.
6. Integración con la terminal.
7. Formateo básico.
8. Navegación a definiciones.
9. Ayuda contextual.
10. Configuración de rutas del compilador.
11. Reconocimiento de proyectos Pyzen.
12. Integración progresiva con el Language Server Protocol.

## Arquitectura

Crear una extensión independiente del compilador.

La extensión se comunicará con `pyzen` mediante una interfaz estable. Cuando se implemente el servidor de lenguaje, este proporcionará diagnósticos, información de tipos y navegación.

## Criterios de aceptación

- La extensión reconoce archivos `.pyzen`.
- El usuario puede compilar desde el editor.
- Los errores de tipos aparecen en las ubicaciones correctas.
- La instalación está documentada.
- La extensión no necesita ejecutar el intérprete de Python.

---

# 20. Fase 16 — Integración con PyCharm

## Objetivo

Preparar el lenguaje para utilizarse desde PyCharm.

## Tareas

1. Investigar los mecanismos de extensión disponibles para la versión objetivo de PyCharm.
2. Definir cómo se reconocerán los archivos `.pyzen`.
3. Integrar el resaltado de sintaxis.
4. Integrar la ejecución del compilador.
5. Mostrar diagnósticos.
6. Configurar proyectos.
7. Añadir navegación y ayuda contextual progresivamente.

No prometer una integración completa hasta que exista una implementación funcional y probada en una versión identificada de PyCharm.

VS Code tendrá prioridad para la primera versión del producto.

---

# 21. Fase 17 — Instalación y distribución

## Objetivo

Distribuir Pyzen para que pueda utilizarse en otros equipos.

## Entregables

- Binario del compilador.
- Runtime necesario.
- Biblioteca estándar.
- Extensión de VS Code.
- Documentación de instalación.
- Ejemplos.
- Notas de versión.
- Comprobaciones de integridad de los artefactos.
- Instrucciones de actualización.

## Plataformas

Orden inicial:

1. Linux x86-64.
2. Windows x86-64.
3. macOS ARM64.

Cada plataforma deberá contar con pruebas propias.

No declarar compatibilidad multiplataforma hasta verificar el compilador, el runtime y el enlazado en el sistema correspondiente.

---

# 22. Fase 18 — Documentación final

## Documentos obligatorios

### Manual del lenguaje

Explica la sintaxis, los tipos y las reglas semánticas.

### Manual del compilador

Explica las fases y la arquitectura.

### Guía de instalación

Permite instalar el compilador desde cero.

### Guía de proyectos

Explica cómo crear, compilar, ejecutar y probar programas.

### Referencia de la CLI

Documenta todos los comandos.

### Referencia de la biblioteca estándar

Documenta las funciones disponibles.

### Guía de VS Code

Explica cómo configurar el editor.

### Guía de contribución

Define cómo añadir características y ejecutar las pruebas.

### Guía de compatibilidad

Enumera las construcciones compatibles con Python, las restricciones y las diferencias.

---

# 23. Flujo de trabajo obligatorio para el agente de IA

El agente debe seguir este procedimiento en cada fase:

1. Leer la especificación y los documentos existentes.
2. Revisar el código actual antes de modificarlo.
3. Identificar los módulos afectados.
4. Proponer una implementación coherente con la arquitectura.
5. Escribir las pruebas antes o junto con el código.
6. Implementar únicamente el alcance de la fase.
7. Ejecutar las pruebas pertinentes.
8. Ejecutar el conjunto completo de pruebas cuando sea viable.
9. Corregir los errores introducidos.
10. Revisar el manejo de errores.
11. Actualizar la documentación.
12. Resumir los cambios realizados.
13. Enumerar los comandos ejecutados y sus resultados.
14. Identificar las limitaciones restantes.
15. Confirmar los criterios de aceptación.

Si una prueba falla, no debe marcar la fase como terminada.

Si falta una decisión importante, debe consultar la especificación y proponer una solución antes de introducir un comportamiento incompatible.

No debe reemplazar una funcionalidad pendiente por una implementación ficticia que solo haga pasar las pruebas.

No debe borrar pruebas para ocultar errores.

No debe marcar como implementada una característica que solo esté parcialmente soportada.

---

# 24. Definición de terminado

Una fase estará terminada únicamente cuando:

- Se hayan implementado sus funcionalidades.
- Existan pruebas adecuadas.
- Las pruebas pertinentes pasen.
- La documentación esté actualizada.
- Los errores estén identificados y tratados.
- No se hayan introducido regresiones conocidas.
- Se hayan cumplido los criterios de aceptación.

El proyecto completo solo podrá considerarse listo para usuarios cuando un usuario nuevo pueda instalarlo, crear un proyecto, compilarlo, ejecutar el binario resultante y trabajar con él desde un editor compatible siguiendo la documentación.

---

# 25. Primera entrega del agente

No implementar todo el lenguaje en una sola ejecución.

La primera entrega debe incluir únicamente:

1. La especificación inicial del lenguaje.
2. La gramática.
3. La estructura del workspace.
4. El sistema de diagnósticos.
5. El lexer inicial.
6. El parser inicial.
7. Pruebas para ambos componentes.
8. Un programa mínimo que pueda analizarse sintácticamente.
9. Documentación para compilar y ejecutar las pruebas.

Después de validar esta entrega, continuar con el sistema de tipos.

La prioridad es construir una base correcta que pueda evolucionar sin tener que reescribir el compilador.