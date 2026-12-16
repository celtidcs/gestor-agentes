# Guía de uso de inspeccion-egui para agentes

Referencia de la versión 0.1.1. El protocolo (peticiones, respuestas, estado, destinos y códigos) está en el `README.md`, que viaja con las copias.

## 1. Qué hace y qué no

- Ejecuta una aplicación de `egui` entera sin ventana ni tarjeta gráfica, con un reloj simulado, y la gobierna por JSON: una petición por línea, una respuesta por línea.
- Describe la pantalla con el árbol de accesibilidad de `egui` (AccessKit), los textos pintados y los textos emergentes; pinta capturas PNG por software.
- Convierte cada gesto (clic, arrastre, tecla, escritura, rueda) en la secuencia de fotogramas que lo reproduce, como una persona.
- Solo depende de `egui` (que en la 0.37 trae siempre AccessKit), `serde_json` y la biblioteca estándar.
- No sirve para otras bibliotecas gráficas ni para la accesibilidad del sistema operativo.
- No abre ventanas, no sale a la red y no lanza programas. Lo que haga la aplicación al pulsar un botón sí lo hace.
- No corta los diálogos nativos: el programa los desactiva (norma N7).
- `#![forbid(unsafe_code)]` y, fuera de las pruebas, `deny` de `clippy::unwrap_used`, `clippy::expect_used` y `clippy::panic` en `src/lib.rs`. Ninguna petición provoca un pánico.

## 2. Cómo se incorpora

- La forma es única y obligatoria: `norma-de-integracion.md` (N1 a N3). Resumen: una copia en `bibliotecas/inspeccion-egui/` y una dependencia por ruta:

```toml
[dependencies]
inspeccion-egui = { path = "bibliotecas/inspeccion-egui" }
```

- No está en crates.io (`publish = false`). Cada programa lleva su propia copia.
- La versión de `egui` del programa tiene que ser la misma `0.MENOR` que la de la biblioteca (hoy 0.37): N2.4.
- El original vive en el repositorio de la biblioteca. Qué programas la usan y con qué versión: el registro común, `registro de proyectos_bibliotecas.md`, en la carpeta que contiene el repositorio de la biblioteca. Un cambio aquí no les llega solo: cada programa vuelve a copiar la etiqueta y pasa sus puertas (N11).

## 3. Uso mínimo

```rust
use inspeccion_egui::{bucle, AplicacionInspeccionable, CarpetaConfinada, Fallo, Sesion, UltimoFotograma};

struct Adaptador { app: MiApp }

impl AplicacionInspeccionable for Adaptador {
    fn fotograma(&mut self, ui: &mut egui::Ui) { self.app.dibujar(ui) }
    fn estado_propio(&self, _ultimo: &UltimoFotograma) -> serde_json::Value { serde_json::json!({}) }
    fn accion_propia(&mut self, _nombre: &str, _datos: &serde_json::Value)
        -> Option<Result<serde_json::Value, Fallo>> { None }
    fn trabajos_pendientes(&self) -> bool { false }
}

fn ejecutar(carpeta: &std::path::Path) -> std::io::Result<()> {
    let carpeta = CarpetaConfinada::nueva(carpeta).map_err(|f| std::io::Error::other(f.a_json().to_string()))?;
    let mut sesion = Sesion::nueva(egui::Context::default(), Adaptador { app: MiApp::default() },
                                   egui::vec2(800.0, 600.0), Some(carpeta));
    bucle::atender(std::io::stdin().lock(), std::io::stdout().lock(), &mut sesion)
}
```

La forma completa, con argumentos y códigos de salida, es `examples/integracion_de_referencia.rs`.

## 4. Reglas que no se saltan

- Un solo módulo `inspeccion` crea la `Sesion` y llama a `bucle::atender` (N3).
- `fotograma` llama a la misma función que la ventana normal (N6.1).
- Toda ruta de una acción propia pasa por la `CarpetaConfinada` (N5.2).
- `accion_propia` devuelve `None` para lo que no conoce (N6.3).
- Los diálogos nativos se desactivan antes de crear la sesión (N7.1).
- Quien maneja el proceso lee cada respuesta y termina con salir (N8).
- Nada de `unwrap`, `expect` ni `panic!` en el adaptador fuera de las pruebas: un fallo es un `Fallo`.

## 5. API pública

### `Sesion<A: AplicacionInspeccionable>`

- `Sesion::nueva(ctx: egui::Context, app: A, tamano: egui::Vec2, carpeta: Option<CarpetaConfinada>) -> Sesion<A>`: activa AccessKit en `ctx`, ejecuta dos fotogramas iniciales (para que el primer estado ya describa la pantalla colocada) y devuelve la sesión. `ctx` debe ser el contexto con que se construyó la aplicación, si se construyó con uno. Sin carpeta, las capturas solo van en la respuesta.
- `atender(&mut self, linea: &str) -> serde_json::Value`: atiende una línea del protocolo y devuelve la respuesta. Nunca falla: lo que no se entiende es una respuesta con `ok: false`.
- `terminada(&self) -> bool`: si se pidió salir.
- `app(&self) -> &A`: la aplicación inspeccionada, para las pruebas del programa.

### `bucle::atender<A, L: BufRead, E: Write>(entrada: L, salida: E, sesion: &mut Sesion<A>) -> std::io::Result<()>`

- Lee líneas hasta el final de la entrada o hasta que la sesión termine. Ignora las líneas en blanco. Una línea con bytes que no son UTF-8 se lee con sustituciones y recibe su respuesta de fallo.
- Escribe cada respuesta en una línea y vacía la salida tras cada una.
- Solo devuelve error si falla leer o escribir.

### `AplicacionInspeccionable`

- `fotograma(&mut self, ui: &mut egui::Ui)`: dibuja un fotograma entero.
- `estado_propio(&self, ultimo: &UltimoFotograma) -> serde_json::Value`: va en `estado.aplicacion`.
- `accion_propia(&mut self, nombre: &str, datos: &serde_json::Value) -> Option<Result<serde_json::Value, Fallo>>`: `datos` es la petición entera. `None` si no la conoce. Tras una acción propia atendida, la sesión avanza hasta el reposo.
- `trabajos_pendientes(&self) -> bool`: si quedan trabajos de fondo cuyo resultado aún no se ve.
- `titulo_de_la_ventana(&self) -> Option<String>`: por omisión `None`. El título que la aplicación fija al crear su ventana. Las órdenes `ViewportCommand::Title` que dé después mandan sobre este.
- `tiempo_maximo_hasta_el_reposo(&self) -> std::time::Duration`: por omisión `TIEMPO_MAXIMO_HASTA_EL_REPOSO_POR_DEFECTO` (10 s). Tope en tiempo real de la espera a los trabajos de fondo.

### `UltimoFotograma`

- `formas(&self) -> &[egui::epaint::ClippedShape]`, `arbol(&self) -> Option<&egui::accesskit::TreeUpdate>`, `pixeles_por_punto(&self) -> f32` y `zonas_emergentes(&self) -> &[egui::Rect]`: lo que salió del último fotograma, para que `estado_propio` lo cruce con su estado.

### `pintado`

- `pintado::textos_pintados(formas: &[ClippedShape]) -> Vec<TextoPintado>`: los textos pintados del fotograma, en orden de pintado.
- `pintado::TextoPintado { texto, rect, recorte, opacidad }`: `rect` es el del texto en puntos, `recorte` el de lo que lo contiene y `opacidad` de 0 a 1: el alfa mayor de sus letras, o el del color impuesto, por el factor de opacidad del `Painter`.

### `CarpetaConfinada`

- `CarpetaConfinada::nueva(ruta: &Path) -> Result<CarpetaConfinada, Fallo>`: la carpeta tiene que existir (si no, `ruta_inexistente`); se guarda su ruta canónica.
- `raiz(&self) -> &Path`.
- `archivo_existente(&self, relativa: &str) -> Result<PathBuf, Fallo>`: para leer. `ruta_no_permitida` o `ruta_inexistente`.
- `archivo_para_escribir(&self, relativa: &str) -> Result<PathBuf, Fallo>`: para escribir. La carpeta que lo contiene tiene que existir y estar dentro (no se crea). Rechaza un destino que sea un enlace simbólico, también uno colgante o que apunte dentro.
- `escribir(&self, relativa: &str, bytes: &[u8]) -> Result<PathBuf, Fallo>`: escribe con un temporal nuevo que renombra encima del destino, sin seguir enlaces.
- `relativa(&self, ruta: &Path) -> Option<String>`: la forma relativa de una ruta de dentro, para el estado.

### `Fallo` y `CodigoDeFallo`

- `Fallo::nuevo(codigo: CodigoDeFallo, detalle: impl Into<String>) -> Fallo`, `codigo(&self) -> CodigoDeFallo` y `a_json(&self) -> serde_json::Value` (`{"codigo": ..., "detalle": ...}`).
- `CodigoDeFallo::como_texto(self) -> &'static str`: el nombre estable del protocolo.

### Funciones sueltas

- `redondear(valor: f32) -> f64`: dos decimales, como todas las medidas de la respuesta.
- `rect_a_json(rect: egui::Rect) -> serde_json::Value`: `{x0, y0, x1, y1, centro: {x, y}}`.
- `TIEMPO_MAXIMO_HASTA_EL_REPOSO_POR_DEFECTO: Duration` = 10 s.

## 6. Cómo se ejecuta una petición

- Cada fotograma avanza el reloj simulado `1/60` s. No se espera en tiempo real salvo a los trabajos de fondo (`trabajos_pendientes`), con una pausa de 5 ms entre fotogramas y el tope de la aplicación.
- Un clic son cinco fotogramas: llegar, detenerse, pulsar, soltar y uno más para que la respuesta muestre el efecto.
- Un destino por `id`, `etiqueta` o `etiqueta_contiene` se pulsa en el centro de la parte visible del control (el rectángulo de interacción de `egui`, recortado a la pantalla). Si no se ve nada, la sesión pide a `egui` `ScrollIntoView` sobre ese nodo, deja correr dos fotogramas y lo vuelve a mirar; si sigue sin verse, `elemento_fuera_de_la_vista`.
- Un destino por `texto` se pulsa en el centro del primer texto pintado que lo contiene.
- Tras una acción propia, y con `avanzar` y `hasta_reposo`, la sesión avanza hasta que `trabajos_pendientes` sea `false` (y un fotograma más para pintarlo) o hasta el tope.

## 7. La captura

- Se teselan las formas del último fotograma con la escala de la pantalla y se rasterizan por software sobre fondo negro, con las texturas vivas (la sesión lleva la cuenta de las que crea y libera `egui`).
- Muestreo por el punto más cercano, sin filtrado. Los bordes suavizados pueden diferir en una unidad de color de la imagen de la tarjeta gráfica.
- PNG propio sin compresión (bloques almacenados de zlib), con CRC-32 y Adler-32; en la respuesta, en Base64.

## 8. Límites conocidos

- Una sola pantalla: las ventanas propias de la aplicación (viewports) no se describen (`../mejoras.md`).
- Lo que la aplicación mide con el reloj real (`Instant`), y no con el de `egui`, avanza en tiempo real, no con el reloj simulado: un mensaje que se muestra «8 segundos» con `Instant` puede haber desaparecido de la pantalla aunque la aplicación lo siga teniendo en su estado.

## 9. Fallos

Los códigos y cuándo salen están en el `README.md`. Qué hacer con cada uno:

- `peticion_mal_formada`, `accion_desconocida`, `destino_no_valido`, `tecla_desconocida`, `modificador_desconocido`, `valor_fuera_de_rango`: la petición está mal; corrígela. La sesión sigue.
- `elemento_no_encontrado`: el control no está en el último fotograma. Pide `estado` y mira `accesibilidad.nodos` y `textos`.
- `elemento_fuera_de_la_vista`: el control existe pero ni desplazando se ve. Cambia el tamaño de la pantalla o despliega lo que lo contiene.
- `ruta_no_permitida`, `ruta_inexistente`, `escritura_fallida`: la ruta sale de la carpeta, no existe o no se pudo escribir.
- `tiempo_agotado`: los trabajos de fondo no terminaron dentro del tope de la aplicación. Si es legítimo, sube el tope en el adaptador (N6.5).
- `accion_rechazada`: la aplicación entiende la acción pero ahora no puede (por ejemplo, otra en curso).
- `argumentos_no_validos`: solo al arrancar, por la salida de errores.

## 10. Pruebas en el programa que la usa

- Las siete de N10, con el adaptador real, como en `examples/integracion_de_referencia.rs`: `Sesion::nueva` con una carpeta temporal propia y `bucle::atender` sobre búferes en memoria. No hace falta lanzar el proceso para ellas.
- Si además hay pruebas de proceso (lanzar el ejecutable con `--inspeccion`), leen cada respuesta (N8.1) y esperan el fin con un tope.
- Las pruebas no necesitan ventana, tarjeta gráfica ni red.

## 11. Pasar de una versión a otra

La 0.1.1 es compatible con la 0.1.0 (solo cambian datos de una prueba interna y el `Cargo.lock`, que fija `serde_json` en la 1.0.157 por los avisos RUSTSEC-2026-0649 y RUSTSEC-2026-0650): no hay nada de qué migrar. Al actualizar la copia de un programa a una versión futura:
1. Sustituye su carpeta `bibliotecas/inspeccion-egui/` por la versión nueva, sin `target/` (N1).
2. Lee el historial de cambios del `README.md` y este apartado en la versión nueva.
3. Compara el módulo `inspeccion` del programa con el nuevo `examples/integracion_de_referencia.rs` y adáptalo.
4. Pasa las puertas del programa en Linux y Windows, con las pruebas de la copia.
5. Pon al día el apartado del programa en el registro común, `registro de proyectos_bibliotecas.md`, en la carpeta que contiene el repositorio de la biblioteca.
