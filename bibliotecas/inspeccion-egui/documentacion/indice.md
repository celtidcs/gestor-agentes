# Base de conocimiento de inspeccion-egui

Punto de entrada para cualquier agente que tenga que usar, conectar, actualizar o revisar esta biblioteca en un programa. Describe la versión 0.1.0.

## Qué leer según lo que vayas a hacer

| Vas a... | Lee entero |
|---|---|
| Integrar la biblioteca en un programa por primera vez | `norma-de-integracion.md` y `../examples/integracion_de_referencia.rs` |
| Actualizar la copia de un programa a una versión nueva | `norma-de-integracion.md` (N11) y `guia-de-uso-para-agentes.md` (apartado 11) |
| Saber qué hace una función, un tipo o una petición del protocolo | `guia-de-uso-para-agentes.md` y el protocolo del `../README.md` |
| Entender por qué una petición falla o el proceso no responde | `problemas-frecuentes.md` |
| Saber qué programas la usan y con qué versión, o anotar un fallo de la biblioteca | `registro de proyectos_bibliotecas.md`, el registro común (ver abajo) |
| Verificar la integración de otro agente | La lista de comprobación al final de `norma-de-integracion.md` |
| Cambiar la propia biblioteca | `../README.md`, el código de `../src/`, sus pruebas de `../src/pruebas.rs`, `../src/pruebas_de_la_vista.rs` y `../tests/`, y `../mejoras.md` |

## Documentos

- `norma-de-integracion.md`: **obligatoria**. La forma única de conectar la biblioteca (N1 a N11) y la lista de comprobación para aceptar una integración.
- `../examples/integracion_de_referencia.rs`: la norma hecha código. El módulo `inspeccion` se copia en el programa y se adapta a su aplicación. Cargo lo compila y `cargo test` ejecuta sus pruebas, así que siempre está al día con la biblioteca.
- `../README.md`: para personas. Contiene **el protocolo** completo (peticiones, respuestas, estado, destinos y códigos de fallo), porque viaja con las copias y se publica con los programas.
- `guia-de-uso-para-agentes.md`: referencia de la API, el rasgo `AplicacionInspeccionable` punto por punto, cómo se ejecuta una petición, la carpeta confinada, los fallos, las pruebas en el programa y el paso de una versión a otra.
- `problemas-frecuentes.md`: síntoma, causa y solución de los fallos habituales.
- `registro de proyectos_bibliotecas.md`: el registro común. Está fuera de este repositorio, en la carpeta que lo contiene, no va con las copias y es común a todas las bibliotecas. Cada programa se da de alta en él, anota con qué versión de la copia trabaja y sus desviaciones de la norma, y deja los fallos que encuentre en la biblioteca. Quien mantiene la biblioteca lo lee al empezar cada sesión.

## Reglas que no se olvidan

- El original es este repositorio, con su git y sus etiquetas `vX.Y.Z`. Es el único sitio donde se cambia su código.
- Una copia por programa, en `bibliotecas/inspeccion-egui/`, idéntica a una etiqueta de este repositorio. No se edita allí, y no se refresca sola ni al compilar: se actualiza a propósito (N11).
- Un solo módulo `inspeccion` por programa: es el único que crea la `Sesion` y llama a `bucle::atender` (N3).
- El fotograma del adaptador es la misma función que dibuja la ventana normal, nunca una imitación (N6.1).
- Los archivos solo se leen y escriben a través de la `CarpetaConfinada` (N5).
- Los diálogos nativos se desactivan antes de crear la sesión (N7.1).
- Quien maneja el proceso lee cada respuesta y termina con salir (N8).
- La versión de `egui` del programa y la de la biblioteca son la misma `0.MENOR` (N2.4).
- Después de integrar o actualizar, se pone al día el apartado del programa en el registro común y la documentación del programa.
- Un fallo encontrado en la biblioteca se anota en ese registro, no se arregla en la copia.
