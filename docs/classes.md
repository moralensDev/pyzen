# Clases y programación orientada a objetos en Pyzen 0.1

**Estado:** implementada en la Fase 13 (sin herencia).

Pyzen 0.1 incorpora clases de nivel superior con sintaxis familiar de Python,
comprobación estática de tipos, inicialización definida obligatoria de todos
los campos en `__init__`, despacho estático de métodos y almacenamiento en la
arena nativa del runtime.

## 1. Declaración de clases

Una clase se declara en el nivel superior de un módulo mediante `class Nombre:`
y contiene declaraciones de campos tipados y definiciones de métodos:

```python
class Usuario:
    nombre: str
    edad: int

    def __init__(self, nombre: str, edad: int) -> None:
        self.nombre = nombre
        self.edad = edad

    def obtener_edad(self) -> int:
        return self.edad

    def cumplir_anio(self) -> None:
        self.edad = self.edad + 1
```

En el cuerpo de la clase solo se admiten:

- Campos tipados sin valor por defecto (`campo: Tipo`).
- Métodos con `self` explícito como primer parámetro (`def metodo(self, ...) -> Tipo:`).
- `pass` (para clases vacías o sin campos).

Las listas de clases base (`class B(A):`), las clases anidadas dentro de
funciones o métodos, los decoradores (`@staticmethod`, `@classmethod`,
`@property`) y los valores por defecto en campos se rechazan con `E1007`.

## 2. Construcción e inicialización (`__init__`)

Para crear una instancia se invoca el nombre de la clase (o `modulo.Clase` si
se importó el módulo) como un constructor:

```python
u: Usuario = Usuario("Ana", 30)
u.cumplir_anio()
print(u.obtener_edad())
```

Reglas de `__init__`:

1. Si la clase declara al menos un campo, **debe** definir `__init__`.
2. `__init__` debe declarar `self` como primer parámetro (`E0319`) y tipo de
   retorno `-> None`.
3. **Asignación definida (`E2013`):** el analizador semántico comprueba que
   **todas** las rutas de ejecución de `__init__` asignan todos los campos de
   la clase antes de terminar, y prohíbe leer `self.campo` o pasar `self` antes
   de que cada campo haya sido inicializado.
4. Si una clase no tiene campos y omite `__init__`, su constructor no recibe
   argumentos (`Clase()`).

## 3. Campos, métodos y composición

- Los tipos de campos admiten cualquier tipo válido de Pyzen: primitivos
  (`int`, `float`, `bool`, `str`), colecciones (`list[T]`, `tuple[...]`) y
  otras clases del mismo módulo o de módulos importados (`modelos.Direccion`),
  incluidas referencias recursivas o mutuamente recursivas entre clases.
- La lectura (`obj.campo`) y la mutación (`obj.campo = valor`) comprueban
  estáticamente que el miembro exista (`E0318`) y que el tipo coincida
  (`E0301`).
- Un nombre de campo y un nombre de método no pueden colisionar en la misma
  clase (`E2002`).
- Como no existe herencia en 0.1, todas las llamadas a métodos se resuelven en
  tiempo de compilación (despacho estático monomórfico).

## 4. Visibilidad entre módulos (`_`)

Sigue la misma regla léxica del sistema de módulos ([modules.md](modules.md)):

- Una clase cuyo nombre empieza por `_` (por ejemplo `class _Interna:`) es
  privada a su módulo (`E2011` al importarla o referenciarla desde fuera).
- Un campo o método cuyo nombre empieza por `_` (excepto `__init__` al
  construir la instancia) solo es accesible dentro del módulo donde se declara
  la clase (`E2011` si otro módulo intenta leerlo, escribirlo o invocarlo).

## 5. Representación en memoria

Cada instancia es un handle opaco de 64 bits gestionado por la arena del
runtime (`pyzen_rt_object_new`, `pyzen_rt_object_get`, `pyzen_rt_object_set`):

- Pasar un objeto a una función o asignarlo a otra variable copia el handle
  (semántica de referencia compartida, igual que `list[T]` y igual que en
  Python).
- Mutar `obj.campo = nuevo` actualiza el almacenamiento en la arena y es
  visible a través de cualquier referencia a esa instancia.
- La memoria se libera en bloque al finalizar el proceso (véase
  [memory-model.md](memory-model.md)).

## 6. Limitaciones intencionales en Pyzen 0.1

- **Sin herencia ni polimorfismo dinámico:** pospuestos para una versión
  posterior una vez estabilizado el modelo base.
- **Sin operadores implícitos sobre instancias:** dos instancias de clase no se
  comparan con `==` ni `!=` (`E0317`), no se imprimen directamente con
  `print(obj)` y no participan en operadores aritméticos ni de indexación. Para
  comparar o formatear instancias, define métodos explícitos (por ejemplo
  `def es_igual(self, otro: Usuario) -> bool:` o `def texto(self) -> str:`).
- **Análisis local de `__init__`:** la inicialización definida de campos se
  verifica directamente sobre el flujo de control de `__init__` (delegar la
  primera asignación de un campo a un método auxiliar produce `E2013`).
