# Norma de integración de inspeccion-egui

Obligatoria para todo programa que use esta biblioteca. Todos los programas la conectan **de la misma forma**, para que un agente que conoce una integración las conozca todas. La referencia ejecutable es `examples/integracion_de_referencia.rs`: Cargo la compila, clippy la revisa y `cargo test` ejecuta sus pruebas.

- Para qué es cada función y cada tipo, y el protocolo: `guia-de-uso-para-agentes.md` y el `README.md`.
- Dudas y fallos habituales: `problemas-frecuentes.md`.
- Qué programas la usan y qué fallos han encontrado: el registro común, `registro de proyectos_bibliotecas.md`, en la carpeta que contiene el repositorio de la biblioteca (no va con las copias).

Si un programa necesita apartarse de una regla, la desviación se anota en su apartado del registro común, con su motivo. Si no está anotada, la desviación es un defecto.

## N1. La copia de la biblioteca

1. Va en `bibliotecas/inspeccion-egui/`, en la raíz del programa. Ninguna otra ruta.
2. Es una copia íntegra de una versión etiquetada de este repositorio (`vX.Y.Z`): `Cargo.toml`, `Cargo.lock`, `LICENSE`, `README.md`, `src/`, `examples/`, `tests/` y `documentacion/`. Sin `target/`, sin `.gitignore` y sin `mejoras.md`.
3. Se copian los bytes de la etiqueta con `git cat-file blob vX.Y.Z:<ruta>`, archivo por archivo. No uses `git archive` en Windows: con `core.autocrlf=true` entrega los archivos con CRLF y la copia deja de ser idéntica.
4. No se edita dentro del programa. Un fallo o una necesidad se anota en el registro común; el cambio se hace en este repositorio, se etiqueta y se vuelve a copiar.
5. Para saber qué versión lleva un programa, mira el `version` de `bibliotecas/inspeccion-egui/Cargo.toml`.

## N2. La dependencia

1. Se declara por ruta, en el `Cargo.toml` del crate que contiene el módulo de N3:

```toml
inspeccion-egui = { path = "bibliotecas/inspeccion-egui" }
```

   (en un workspace, la ruta relativa desde ese crate, como `../../bibliotecas/inspeccion-egui`).
2. Si el programa es un workspace, la copia es miembro del workspace. Así sus pruebas corren con las del programa.
3. Si no lo es, las puertas del programa y su CI añaden `cargo test --manifest-path bibliotecas/inspeccion-egui/Cargo.toml --target-dir <carpeta fuera de la copia>`. El `--target-dir` evita que quede un `target/` dentro de la copia.
4. La versión de `egui` del programa y la de la biblioteca tienen que ser compatibles (la misma `0.MENOR`): si no, Cargo compila dos `egui` y el adaptador no compila, porque sus tipos no son los mismos. Al subir `egui` en el programa, sube antes la biblioteca.

## N3. Un solo módulo conecta la biblioteca

1. El programa tiene **un** módulo, llamado `inspeccion`, que es el único que crea una `Sesion` y llama a `bucle::atender`. Se copia de `examples/integracion_de_referencia.rs`.
2. Ese módulo contiene el adaptador: el tipo que implementa `AplicacionInspeccionable` envolviendo la aplicación. Si el adaptador crece, puede ir en submódulos de `inspeccion`, nunca fuera.
3. Fuera de ese módulo solo se usa la función que lo arranca (en la referencia, `inspeccion::pedida` e `inspeccion::ejecutar`, llamadas desde `main`). Ningún otro archivo del programa importa `inspeccion_egui`.

## N4. Cómo se arranca

1. La inspección se pide por la línea de órdenes, con `--inspeccion` y una carpeta obligatoria, `--carpeta <ruta>`, como en la referencia. Sin carpeta, el proceso escribe el fallo en JSON por la salida de errores y termina con el código 2.
2. Códigos de salida: 0 si la sesión termina con normalidad (se pide salir o se cierra la entrada), 1 si falla leer la entrada o escribir la salida, 2 si los argumentos o la carpeta no valen.
3. El modo de inspección no abre ventana ni crea la de `eframe`: el programa sale de `main` por la inspección antes de arrancar su interfaz normal.
4. El tamaño inicial de la pantalla simulada es el de la ventana inicial del programa, tomado de la misma constante.

## N5. La carpeta y lo que escribe la aplicación

1. La `CarpetaConfinada` de los argumentos es el único sitio donde la inspección lee y escribe archivos: capturas y lo que abran o guarden las acciones propias.
2. Las acciones propias que reciben una ruta la resuelven con `CarpetaConfinada::archivo_existente` (leer) o `archivo_para_escribir`/`escribir` (escribir), nunca con la ruta tal cual.
3. Si la aplicación guarda preferencias, copias de recuperación o registros, en la inspección van a una subcarpeta de la carpeta autorizada, para no tocar el perfil de quien la ejecuta. Lo que no se pueda desviar se dice en la documentación del programa.

## N6. El adaptador

1. `fotograma` llama a la misma función que dibuja la aplicación en su ventana normal. Nunca una copia ni una versión simplificada.
2. `estado_propio` añade solo lo que no se ve en la accesibilidad ni en los textos pintados (datos del documento, estado interno útil para comprobar). Con nombres de campo estables: son contrato para quien inspecciona.
3. `accion_propia` devuelve `None` para lo que no conoce, para que la biblioteca responda `accion_desconocida`. Un fallo se devuelve como `Fallo` con su `CodigoDeFallo`, nunca con un pánico.
4. `trabajos_pendientes` dice la verdad sobre los trabajos de fondo cuyo resultado aún no se ve. Si siempre dice `false`, las respuestas pueden llegar antes de que se vea el efecto.
5. `tiempo_maximo_hasta_el_reposo` solo se implementa si los trabajos de fondo del programa pueden tardar más de `TIEMPO_MAXIMO_HASTA_EL_REPOSO_POR_DEFECTO` (10 s). Su valor va en una constante con nombre y motivo.

## N7. Diálogos nativos y salidas al exterior

1. Antes de crear la sesión, el programa desactiva sus diálogos nativos (abrir, guardar, elegir carpeta): sin ventana no hay quien los cierre y el proceso se bloquearía. Desactivados, responden como si la persona hubiera cancelado.
2. Lo que la inspección no corta (red, otros programas lanzados al pulsar un botón) se dice en la documentación del programa.

## N8. Quien maneja el proceso

1. Lee cada respuesta antes de mandar la siguiente petición o de dejar de leer. Una respuesta trae el estado entero y puede ocupar decenas de kilobytes; sin leerla, la tubería de la salida se llena (en Windows, unos pocos kilobytes) y el proceso se bloquea.
2. Termina con `{"accion":"salir"}` y espera el fin del proceso. La respuesta a salir es corta a propósito.
3. Mira el `codigo` del error, nunca el `detalle`, que puede cambiar.

## N9. Documentación del programa

1. El programa documenta solo lo suyo: cómo se arranca (argumentos), qué añade `estado_propio`, sus acciones propias y sus límites. El protocolo común remite al `README.md` de `bibliotecas/inspeccion-egui/`.
2. No copia el protocolo en su documentación: se quedaría atrás al actualizar la copia.

## N10. Pruebas mínimas del programa

Con su adaptador real, en carpetas temporales propias y sin ventana, el programa prueba como mínimo estos casos, que son los de la referencia:
1. Los argumentos piden la inspección y exigen la carpeta.
2. El estado describe la aplicación: un control conocido está en la accesibilidad y `estado_propio` aparece en `aplicacion`.
3. Un clic por etiqueta pulsa un control y la aplicación lo nota.
4. Tras pulsar un campo de texto, lo escrito llega a la aplicación.
5. La captura se escribe dentro de la carpeta, y una ruta que sale de ella se rechaza sin escribir nada.
6. Cada acción propia llega a la aplicación, y una desconocida da `accion_desconocida`.
7. Salir responde con una línea corta, sin el estado, y cierra el bucle.

Además, si el programa escribe preferencias o copias en la inspección: van a la subcarpeta de la carpeta autorizada (N5.3).

## N11. Actualizar la copia

1. Copia la versión etiquetada nueva sobre `bibliotecas/inspeccion-egui/` (N1).
2. Lee su entrada en el historial de cambios del `README.md` y, si rompe la compatibilidad, el apartado de migración de `guia-de-uso-para-agentes.md`.
3. Adapta el módulo `inspeccion` comparándolo con el nuevo `examples/integracion_de_referencia.rs`.
4. Pasa las puertas del programa en Linux y Windows, incluidas las pruebas de la copia (N2).
5. Pon al día el apartado del programa en el registro común: versión de la copia, fecha, desviaciones y puertas pasadas.
6. Revisa la documentación del programa que hable de la inspección (N9) y su historial de cambios.

## Lista de comprobación para aceptar una integración

Quien verifica marca cada punto ejecutando o mirando el archivo, nunca de memoria:

- [ ] N1: `bibliotecas/inspeccion-egui/` es idéntica, archivo por archivo, a la etiqueta que dice su `Cargo.toml` (compara con `sha256sum` contra `git cat-file blob`).
- [ ] N2: dependencia por ruta; las pruebas de la copia corren en las puertas y en la CI; `cargo tree -d -p egui` no muestra dos `egui`.
- [ ] N3: un `grep -rn "inspeccion_egui" src` solo encuentra el módulo `inspeccion`; `Sesion::nueva` y `bucle::atender` solo aparecen allí.
- [ ] N4: sin `--carpeta`, el proceso termina con el código 2 y el fallo en JSON por la salida de errores (una prueba de proceso lo comprueba).
- [ ] N5: un `grep` de las acciones propias con rutas encuentra `archivo_existente` o `archivo_para_escribir`; una ruta con `..` da `ruta_no_permitida` (prueba N10.5).
- [ ] N6: `fotograma` llama a la función de dibujo de la ventana normal (mirar el adaptador); una mutación que deja `estado_propio` sin un campo da rojo en la prueba N10.2.
- [ ] N7: los diálogos nativos se desactivan antes de crear la sesión (mirar el arranque; una prueba lo comprueba si el programa tiene cómo).
- [ ] N8: la documentación del programa dice que hay que leer cada respuesta y terminar con salir.
- [ ] N9: la documentación del programa remite al `README.md` de la biblioteca y no copia el protocolo.
- [ ] N10: las siete pruebas existen y fallan si se rompe lo que vigilan.
- [ ] N11: el apartado del programa en el registro común está al día.
