# Problemas frecuentes

El síntoma es lo que ve quien maneja el proceso: el `codigo` del error de la respuesta, lo que escribe el proceso por la salida de errores o lo que hace (o no hace) el proceso.

## El proceso no termina después de mandar salir

- ¿Quien lo maneja dejó de leer la salida antes? Una respuesta anterior puede no caber en la tubería (en Windows caben unos pocos kilobytes) y el proceso se queda bloqueado escribiéndola. Lee cada respuesta antes de mandar la siguiente petición (N8.1; `README.md`, «El protocolo»).
- ¿La copia es anterior a la respuesta corta de salir? Desde la 0.1.0 salir responde sin estado. Comprueba la versión (N1.5).
- ¿La aplicación espera a sus hilos al soltarse (un `Drop` que hace `join`)? El proceso termina cuando la aplicación termina de soltarse; eso es del programa, no de la biblioteca.

## El proceso no responde a la primera petición

- ¿Se abrió un diálogo nativo? Sin ventana nadie lo cierra. Desactívalos antes de crear la sesión (N7.1).
- ¿El programa arrancó su interfaz normal en lugar de la inspección? La inspección sale de `main` antes de crear la ventana (N4.3).

## La respuesta es `elemento_no_encontrado`

- El control no está en el último fotograma: puede estar en un menú cerrado o en una pestaña que no se ve. Pide `estado` y mira `accesibilidad.nodos` (guía, apartado 9).
- `etiqueta` exige la etiqueta exacta; prueba `etiqueta_contiene`. Lo que se pinta a mano no tiene nodo: usa `texto`.

## La respuesta es `elemento_fuera_de_la_vista`

- El control existe, pero ni desplazando su panel se ve: por ejemplo, un panel sin desplazamiento o una pantalla demasiado pequeña. Cambia el tamaño con `tamano_pantalla` o abre lo que lo contiene (guía, apartado 6).

## El clic llega a otro control

- Con un destino `x` e `y`, el punto es el que se da, aunque haya otro control encima. Usa un destino por `id` o `etiqueta`, que pulsa en la parte visible del control (guía, apartado 6).

## La respuesta es `tiempo_agotado`

- `trabajos_pendientes` del adaptador no llega a ser `false` dentro del tope. ¿El trabajo de verdad tarda más? Sube el tope en el adaptador con `tiempo_maximo_hasta_el_reposo` (N6.5). ¿Nunca termina? Es un fallo del programa, o `trabajos_pendientes` no dice la verdad (N6.4).

## La respuesta llega antes de que se vea el efecto

- `trabajos_pendientes` dice `false` mientras hay un trabajo de fondo en marcha (N6.4).
- El efecto depende del reloj real de la aplicación (`Instant`), no del de `egui`: pide `avanzar` o `esperar` o vuelve a mirar (guía, apartado 8).

## El estado dice algo que ya no se ve en pantalla

- La aplicación guarda el dato aunque haya dejado de mostrarlo (un mensaje temporal medido con el reloj real). Mira `textos` para saber si se ve de verdad (guía, apartado 8).

## La respuesta es `ruta_no_permitida` con una ruta que parece de dentro

- La ruta es absoluta, lleva unidad o sube con `..`; o, resueltos los enlaces del disco, cae fuera de la carpeta; o el destino de una escritura es un enlace simbólico. Usa una ruta relativa sin enlaces (N5; `README.md`).
- Sin carpeta en la sesión, toda captura en archivo da `ruta_no_permitida`.

## El adaptador no compila: tipos de `egui` distintos

- El programa y la copia usan versiones de `egui` incompatibles y Cargo compila dos. Iguala la `0.MENOR` (N2.4). `cargo tree -d -p egui` lo muestra.

## La copia de la biblioteca no coincide con la etiqueta

- Se copió con `git archive` en Windows o se editó dentro del programa. Vuelve a copiarla con `git cat-file blob` (N1.3, N1.4).

## Error de compilación al actualizar a una versión nueva

- Una firma ha cambiado. Lee el historial de cambios del `README.md` y el apartado 11 de `guia-de-uso-para-agentes.md`, y compara tu módulo `inspeccion` con el nuevo `examples/integracion_de_referencia.rs` (N11.3).

## Las pruebas del programa tocan el equipo real

- Alguna prueba usa una carpeta que no es temporal y propia, o deja abierto un diálogo nativo. Las pruebas montan la sesión con una carpeta temporal propia que se borra al terminar (N10; guía, apartado 10).

## Ninguna de estas causas

- Anota el fallo en tu apartado del registro común, `registro de proyectos_bibliotecas.md`, en la carpeta que contiene el repositorio de la biblioteca, con cómo reproducirlo. No lo arregles en la copia de tu programa (N1.4).
