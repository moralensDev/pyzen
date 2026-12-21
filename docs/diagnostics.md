# Sistema de diagnósticos de Pyzen

**Estado:** Fase 2 completada al 100 % en `pyzen-diagnostics` (terminal en texto
plano, colores ANSI opcionales y serialización JSON RFC 8259) e integrada con
`pyzen-lexer`, `pyzen-parser`, `pyzen-sema` y `pyzen-ir`.

## 1. Objetivos

1. Un modelo común para errores, avisos, notas y ayudas.
2. Códigos estables e identificables.
3. Ubicaciones correctas en archivos UTF-8.
4. Mensajes claros y accionables.
5. Presentación legible en terminal.
6. Estructura reutilizable por editores y futuros servidores de lenguaje.
7. Pruebas reproducibles del formato.

## 2. Modelo

```rust
pub struct Diagnostic {
    pub code: DiagnosticCode,
    pub severity: Severity,
    pub message: String,
    pub labels: Vec<Label>,
    pub notes: Vec<String>,
    pub help: Option<String>,
}

pub struct Label {
    pub span: Span,
    pub message: String,
    pub style: LabelStyle,
}

pub enum Severity {
    Error,
    Warning,
    Note,
    Help,
}

pub enum LabelStyle {
    Primary,
    Secondary,
}
```

Reglas:

- Un error tiene al menos una etiqueta primaria cuando existe una ubicación.
- Las etiquetas secundarias aportan contexto.
- Las notas y ayudas son opcionales.
- Los mensajes no dependen de pánicos internos.
- Los diagnósticos son datos; no se imprimen directamente desde las fases.

## 3. Códigos

Los códigos son cadenas estables con el formato `E` o `W` seguido de cuatro
dígitos. No se reutilizan. Si un diagnóstico deja de existir, se marca como
obsoleto; no se asigna su código a otro significado.

### 3.1. Lexer (`E0xxx`)

| Código | Significado |
| --- | --- |
| `E0001` | Carácter no válido |
| `E0002` | Indentación inválida |
| `E0003` | Cadena sin cerrar |
| `E0004` | Escape no válido |
| `E0005` | Literal numérico no válido o fuera de rango |
| `E0006` | Mezcla de tabuladores y espacios en la indentación |
| `E0007` | Final de línea no válido |
| `E0008` | Token no válido |

### 3.2. Parser (`E1xxx`)

| Código | Significado |
| --- | --- |
| `E1001` | Token inesperado |
| `E1002` | Se esperaba un token |
| `E1003` | Sintaxis no válida |
| `E1004` | Anotación de tipo no válida |
| `E1005` | Se esperaba una anotación de tipo |
| `E1006` | Destino de asignación no válido |
| `E1007` | Construcción no admitida en esta versión |

### 3.3. Análisis semántico (`E2xxx`)

| Código | Significado |
| --- | --- |
| `E2001` | Nombre no definido |
| `E2002` | Definición duplicada |
| `E2003` | Variable usada antes de estar asignada |
| `E2004` | `break` fuera de un bucle |
| `E2005` | `continue` fuera de un bucle |
| `E2006` | `return` fuera de una función |
| `E2007` | Ruta sin retorno en función no `None` |
| `E2008` | Ámbito no válido |
| `E2009` | Módulo no encontrado |
| `E2010` | Ciclo de importación entre módulos |
| `E2011` | Acceso o importación de símbolo privado (`_`) |
| `E2012` | Dependencia local o versión SemVer no válida en `pyzen.toml` |
| `E2013` | Campo de clase no inicializado en todas las rutas |

### 3.4. Tipos (`E03xx`)

| Código | Significado |
| --- | --- |
| `E0301` | Tipo incompatible en asignación o declaración |
| `E0302` | Tipo incompatible en argumento |
| `E0303` | Tipo incompatible en retorno |
| `E0304` | Operación no admitida para los tipos dados |
| `E0305` | Condición no booleana |
| `E0306` | Tipo desconocido |
| `E0307` | Conversión no admitida |
| `E0308` | El nombre no es una función |
| `E0309` | Aridad incorrecta |
| `E0311` | Uso no admitido de `None` |
| `E0312` | Elementos de lista de tipos distintos |
| `E0313` | Tupla incompatible o iteración heterogénea |
| `E0314` | Índice no válido |
| `E0315` | No se puede inferir el tipo de una lista vacía |
| `E0316` | Tipo no iterable |
| `E0317` | Comparación no admitida para el tipo |
| `E0318` | Miembro (campo o método) desconocido |
| `E0319` | `self` ausente o con tipo incorrecto en un método |
| `E0320` | Falta la anotación de tipo en la primera asignación |

### 3.5. IR (`E4xxx`)

| Código | Significado |
| --- | --- |
| `E4001` | IR no válida |
| `E4002` | Fallo del verificador de IR |
| `E4003` | Bloque básico mal formado |

### 3.6. Backend y enlazado (`E5xxx`)

| Código | Significado |
| --- | --- |
| `E5001` | Tipo no soportado por el backend |
| `E5002` | Fallo de generación de código |
| `E5003` | Fallo de enlazado |

### 3.7. Runtime (`E6xxx`)

| Código | Significado |
| --- | --- |
| `E6001` | División o resto por cero |
| `E6002` | Desbordamiento de entero |
| `E6003` | Índice fuera de rango o negativo |
| `E6004` | Fallo de asignación de memoria |
| `E6005` | Error de entrada/salida |
| `E6006` | Aserción fallida (`assert_true`) o pánico explícito (`panic`) |
| `E6007` | Valor, dominio o formato inválido en tiempo de ejecución |

### 3.8. CLI (`E7xxx`)

| Código | Significado |
| --- | --- |
| `E7001` | Uso incorrecto de la CLI |
| `E7002` | Archivo no encontrado |
| `E7003` | Error de entrada/salida de archivos |

### 3.9. Avisos (`W2xxx`)

| Código | Significado |
| --- | --- |
| `W2001` | Código inalcanzable |
| `W2002` | Variable no usada |
| `W2003` | Función no usada |
| `W2004` | Parámetro no usado |

## 4. Presentación en terminal

Formato de referencia:

```text
error[E0301]: tipo incompatible en la asignación
 --> main.pyzen:4:13
  |
4 | edad: int = "veinte"
  |             ^^^^^^^^ se esperaba int, se recibió str
  |
  = ayuda: proporciona un valor entero o cambia el tipo declarado
  = nota: la variable se declaró como int en la línea 4
```

Reglas:

- La primera línea es `severidad[código]: mensaje`.
- Las severidades visibles son `error`, `aviso`, `nota` y `ayuda`.
- La ubicación es `archivo:línea:columna`, con línea y columna base 1.
- El número de línea se alinea a la derecha.
- La etiqueta primaria usa `^`; las secundarias usan `-`.
- Las notas y ayudas usan `= nota:` y `= ayuda:`.
- El diagnóstico termina con un salto de línea.
- El texto se muestra sin colores en 0.1. El color es una mejora futura.
- Los tabuladores se expanden a 8 columnas para alinear las marcas.
- Las columnas cuentan escalares Unicode, no bytes.

### 4.1. Etiquetas de varias líneas

El renderizador de 0.1 subraya la primera línea de una etiqueta que abarca
varias líneas y añade `...` al mensaje. Las etiquetas multilínea completas se
implementarán más adelante.

### 4.2. Etiquetas sin ubicación

Un diagnóstico puede no tener etiquetas si el error no está asociado a una
ubicación concreta (por ejemplo, un fallo de enlazado). En ese caso se omite el
bloque de código.

## 5. Posiciones y UTF-8

`pyzen-source` mantiene:

- Offsets en bytes.
- Línea y columna en escalares Unicode.
- Líneas con `LF` y `CRLF`.
- El texto de una línea sin el salto final.

Los diagnósticos usan `Span` para conservar el rango original. La conversión a
línea/columna se hace en el momento de renderizar.

## 6. Diagnósticos estructurados

El modelo público de `pyzen-diagnostics` ya es estructurado. Está previsto:

- Serialización JSON para editores.
- Un servidor de lenguaje (LSP) en una fase posterior.
- Códigos y categorías estables.
- Mensajes localizables en el futuro.

No se ha añadido una dependencia de serialización en 0.1 para mantener el
workspace mínimo.

## 7. Pruebas

`pyzen-diagnostics` incluye pruebas de:

- Formato exacto de un error con etiqueta primaria.
- Ayuda y notas.
- Etiquetas secundarias.
- Varias etiquetas.
- UTF-8 y columnas.
- CRLF.
- Diagnósticos sin etiquetas.
- Códigos y severidades.

Las fases posteriores añadirán pruebas para cada código de error real.

## 8. Estado actual

Implementado:

- `Diagnostic`, `Severity`, `Label`, `LabelStyle`.
- Catálogo de códigos.
- Renderizado en terminal sin color (`render`) y con colores ANSI opcionales
  (`render_ansi`, `Renderer::with_ansi`).
- Serialización JSON RFC 8259 sin dependencias externas (`render_json`,
  `render_json_array`) con posiciones de byte y línea/columna base 1.
- Soporte de etiquetas primarias y secundarias, notas y ayudas.
- Pruebas unitarias y de integración.
- Integración completa con `pyzen-lexer`, `pyzen-parser`, `pyzen-sema` y
  `pyzen-ir`.

Mejoras futuras para fases de producto (Fases 15-18):

- Etiquetas multilínea expandidas.
- Internacionalización de mensajes.
- Servidor LSP dedicado.
