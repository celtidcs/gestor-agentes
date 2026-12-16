//! Pruebas mínimas de la integración de inspeccion-egui (N10 de su norma), con la ventana real de
//! Gestor Agentes y un motor de prueba que no lee el equipo, en carpetas temporales propias.
//! Además: la inspección no borra, no prepara ni lanza nada, y deja su configuración en su
//! subcarpeta.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, missing_docs)]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use gestor_agentes::inspeccion::{self, Adaptador};
use gestor_agentes::textos;
use gestor_agentes::trabajos::{DiscoDelMotor, LanzadorDeAgentes};
use inspeccion_egui::{bucle, Sesion};
use lanzador::{ErrorDeLanzamiento, Herramienta, PeticionDeLanzamiento, PlanDeLanzamiento};
use nucleo::actualizaciones::Version;
use nucleo::cuentas_de_agentes::{CuentaManual, CuentasDelEquipo};
use nucleo::migracion_de_claude::{ErrorDeMigracion, MigracionHecha};
use serde_json::{json, Value};

/// Ancho de pantalla, en puntos, con el que caben todas las columnas de una fila aunque la ruta
/// sea larga, como las carpetas temporales de Windows (unos 90 caracteres con el prefijo \\?\).
/// Con el ancho inicial de 900 la columna Estado puede quedar fuera y el clic no llega.
const ANCHO_PARA_TODA_LA_FILA: u32 = 1600;
/// Alto de pantalla de esas pruebas: el inicial de la ventana.
const ALTO_DE_LA_PANTALLA: u32 = 600;

/// Lo más que ocupa la respuesta a salir: una línea corta, sin el estado.
const TOPE_DE_LA_RESPUESTA_A_SALIR: usize = 512;

/// Carpeta temporal propia de una prueba, retirada al terminar.
struct Carpeta(PathBuf);

impl Carpeta {
    fn nueva() -> Self {
        static SIGUIENTE: AtomicU64 = AtomicU64::new(0);
        let numero = SIGUIENTE.fetch_add(1, Ordering::Relaxed);
        let instante = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|desde| desde.as_nanos())
            .unwrap_or_default();
        let ruta = std::env::temp_dir().join(format!(
            "gestor_inspeccion_{}_{numero}_{instante}",
            std::process::id()
        ));
        std::fs::create_dir_all(&ruta).unwrap();
        Self(ruta)
    }

    fn argumentos(&self) -> Vec<String> {
        vec![
            "gestor-agentes".to_owned(),
            inspeccion::ARGUMENTO_DE_INSPECCION.to_owned(),
            inspeccion::ARGUMENTO_DE_LA_CARPETA.to_owned(),
            self.0.display().to_string(),
        ]
    }
}

impl Drop for Carpeta {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Motor de prueba: no encuentra ejecutables ni cuentas y no toca el disco.
struct MotorDePrueba;

impl LanzadorDeAgentes for MotorDePrueba {
    fn planificar(
        &self,
        _peticion: &PeticionDeLanzamiento,
    ) -> Result<PlanDeLanzamiento, ErrorDeLanzamiento> {
        panic!("la prueba no lanza agentes")
    }
    fn detectar_ejecutable(&self, _: Herramienta, _: Option<&Path>) -> Option<PathBuf> {
        None
    }
    fn version_del_ejecutable(&self, _: &Path) -> Option<Version> {
        None
    }
    fn ejecutar(&self, _: &PlanDeLanzamiento) -> Result<(), ErrorDeLanzamiento> {
        panic!("el motor de la inspección no debe llegar al real para lanzar")
    }
}

impl DiscoDelMotor for MotorDePrueba {
    fn carpeta_personal(&self) -> Option<PathBuf> {
        None
    }
    fn existe_carpeta(&self, ruta: &Path) -> bool {
        ruta.is_dir()
    }
    fn borrar_carpeta(&self, _: &Path) -> std::io::Result<()> {
        panic!("el motor de la inspección no debe llegar al real para borrar")
    }
    fn tamano(&self, _: &Path) -> Option<u64> {
        None
    }
    fn cuentas_del_equipo(&self, _: &Path, _: &[CuentaManual]) -> CuentasDelEquipo {
        CuentasDelEquipo::default()
    }
    fn migrar_estado_de_claude(
        &self,
        _: &Path,
    ) -> Result<Option<MigracionHecha>, ErrorDeMigracion> {
        panic!("el motor de la inspección no debe llegar al real para migrar")
    }
}

fn sesion_en(carpeta: &Carpeta) -> Sesion<Adaptador> {
    let autorizada = inspeccion::carpeta_de(&carpeta.argumentos()).unwrap();
    inspeccion::sesion_con(autorizada, |_| MotorDePrueba).unwrap()
}

/// Manda las peticiones por el bucle, como un proceso, y devuelve las respuestas.
fn conversar(sesion: &mut Sesion<Adaptador>, peticiones: &[Value]) -> Vec<Value> {
    let entrada: String = peticiones.iter().map(|p| format!("{p}\n")).collect();
    let mut salida = Vec::new();
    bucle::atender(entrada.as_bytes(), &mut salida, sesion).unwrap();
    String::from_utf8(salida)
        .unwrap()
        .lines()
        .map(|linea| serde_json::from_str(linea).unwrap())
        .collect()
}

fn codigo(respuesta: &Value) -> &str {
    respuesta["error"]["codigo"]
        .as_str()
        .unwrap_or("sin código")
}

fn etiquetas(estado: &Value) -> Vec<String> {
    estado["accesibilidad"]["nodos"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|nodo| nodo["etiqueta"].as_str().map(str::to_owned))
        .collect()
}

/// N10.1: los argumentos piden la inspección y exigen la carpeta.
#[test]
fn n1_los_argumentos_piden_la_inspeccion_y_exigen_la_carpeta() {
    let carpeta = Carpeta::nueva();
    assert!(inspeccion::pedida(&carpeta.argumentos()));
    assert!(!inspeccion::pedida(&["gestor-agentes".to_owned()]));
    let sin_carpeta = [
        "gestor-agentes".to_owned(),
        inspeccion::ARGUMENTO_DE_INSPECCION.to_owned(),
    ];
    let fallo = inspeccion::carpeta_de(&sin_carpeta).unwrap_err();
    assert_eq!(fallo.a_json()["codigo"], "argumentos_no_validos");
}

/// N10.2: el estado describe la ventana real y trae el estado propio, y la configuración queda en
/// la subcarpeta de la carpeta autorizada.
#[test]
fn n2_el_estado_describe_la_ventana() {
    let carpeta = Carpeta::nueva();
    let mut sesion = sesion_en(&carpeta);
    let respuestas = conversar(&mut sesion, &[json!({"accion":"estado"})]);
    let estado = &respuestas[0]["estado"];
    assert!(
        etiquetas(estado).iter().any(|e| e == textos::BOTON_AGREGAR),
        "falta el botón: {estado}"
    );
    assert_eq!(estado["aplicacion"]["pestana"], "proyectos");
    assert_eq!(estado["aplicacion"]["proyectos"], json!([]));
    assert_eq!(estado["aplicacion"]["simuladas"], json!([]));
    assert!(carpeta.0.join(inspeccion::SUBCARPETA_DE_DATOS).is_dir());
}

/// N10.3: un clic por etiqueta cambia de pestaña.
#[test]
fn n3_un_clic_por_etiqueta_cambia_la_ventana() {
    let carpeta = Carpeta::nueva();
    let mut sesion = sesion_en(&carpeta);
    let respuestas = conversar(
        &mut sesion,
        &[json!({"accion":"clic","etiqueta":textos::PESTANA_AGENTES})],
    );
    assert_eq!(respuestas[0]["ok"], true, "{}", respuestas[0]);
    assert_eq!(respuestas[0]["estado"]["aplicacion"]["pestana"], "agentes");
    assert_eq!(sesion.app().ventana().pestana_visible(), "agentes");
}

/// N10.4: tras pulsar un campo de texto, lo escrito llega a la aplicación. El único campo de la
/// ventana es la ruta de un agente en la pestaña Agentes.
#[test]
fn n4_escribir_en_un_campo_llega_a_la_aplicacion() {
    let carpeta = Carpeta::nueva();
    let mut sesion = sesion_en(&carpeta);
    let estado = &conversar(
        &mut sesion,
        &[json!({"accion":"clic","etiqueta":textos::PESTANA_AGENTES})],
    )[0]["estado"];
    let campo = estado["accesibilidad"]["nodos"]
        .as_array()
        .unwrap()
        .iter()
        .find(|nodo| nodo["rol"] == "TextInput")
        .expect("un campo de texto en la pestaña Agentes")
        .clone();
    let centro = &campo["rect"]["centro"];
    let respuestas = conversar(
        &mut sesion,
        &[
            json!({"accion":"clic","x":centro["x"],"y":centro["y"]}),
            json!({"accion":"escribir","texto":"/opt/claude"}),
        ],
    );
    assert_eq!(respuestas[1]["ok"], true, "{}", respuestas[1]);
    assert!(sesion.app().ventana().aplicacion().rutas_cambiadas());
}

/// N10.5: la captura se escribe dentro de la carpeta; una ruta que sale se rechaza sin escribir.
#[test]
fn n5_la_captura_queda_dentro_de_la_carpeta() {
    let carpeta = Carpeta::nueva();
    let mut sesion = sesion_en(&carpeta);
    let respuestas = conversar(
        &mut sesion,
        &[
            json!({"accion":"captura","archivo":"pantalla.png"}),
            json!({"accion":"captura","archivo":"../fuera.png"}),
        ],
    );
    assert_eq!(respuestas[0]["ok"], true, "{}", respuestas[0]);
    assert!(carpeta.0.join("pantalla.png").is_file());
    assert_eq!(codigo(&respuestas[1]), "ruta_no_permitida");
    assert!(!carpeta.0.parent().unwrap().join("fuera.png").exists());
}

/// N10.6: cada acción propia llega a la aplicación y una desconocida da accion_desconocida. Con
/// la respuesta del selector fijada, «Agregar Proyecto» añade la carpeta; sin ella, el selector
/// responde como cancelado y no añade nada.
#[test]
fn n6_las_acciones_propias_llegan_a_la_aplicacion() {
    let carpeta = Carpeta::nueva();
    std::fs::create_dir_all(carpeta.0.join("proyecto")).unwrap();
    let mut sesion = sesion_en(&carpeta);
    let respuestas = conversar(
        &mut sesion,
        &[
            json!({"accion":"clic","etiqueta":textos::BOTON_AGREGAR}),
            json!({"accion":inspeccion::ACCION_RESPONDER_SELECTOR,"ruta":"proyecto"}),
            json!({"accion":"clic","etiqueta":textos::BOTON_AGREGAR}),
            json!({"accion":"esperar","segundos":1}),
            json!({"accion":inspeccion::ACCION_RESPONDER_SELECTOR,"ruta":"../fuera"}),
            json!({"accion":"no_existe"}),
        ],
    );
    assert_eq!(
        respuestas[0]["estado"]["aplicacion"]["proyectos"],
        json!([])
    );
    assert_eq!(respuestas[1]["ok"], true, "{}", respuestas[1]);
    let proyectos = respuestas[3]["estado"]["aplicacion"]["proyectos"]
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(proyectos.len(), 1, "{}", respuestas[3]);
    assert!(proyectos[0].as_str().unwrap().ends_with("proyecto"));
    assert_eq!(codigo(&respuestas[4]), "ruta_no_permitida");
    assert_eq!(codigo(&respuestas[5]), "accion_desconocida");
}

/// N10.7: salir responde con una línea corta, sin el estado, y cierra el bucle.
#[test]
fn n7_salir_responde_corto_y_cierra_el_bucle() {
    let carpeta = Carpeta::nueva();
    let mut sesion = sesion_en(&carpeta);
    let respuestas = conversar(
        &mut sesion,
        &[json!({"accion":"salir"}), json!({"accion":"estado"})],
    );
    assert_eq!(respuestas.len(), 1, "{respuestas:?}");
    assert_eq!(respuestas[0]["ok"], true);
    assert!(respuestas[0].get("estado").is_none());
    assert!(respuestas[0].to_string().len() <= TOPE_DE_LA_RESPUESTA_A_SALIR);
    assert!(sesion.terminada());
}

/// Lo más que se espera, en segundos de uno en uno, a que la ventana llegue a un estado: de sobra
/// para una VM recién arrancada, donde el diálogo y el trabajo de fondo tardan más.
const TOPE_DE_ESPERA_EN_SEGUNDOS: usize = 20;

/// Espera de segundo en segundo hasta que el estado cumpla `listo`, como mucho
/// [`TOPE_DE_ESPERA_EN_SEGUNDOS`]. Devuelve el último estado.
fn esperar_hasta(sesion: &mut Sesion<Adaptador>, listo: impl Fn(&Value) -> bool) -> Value {
    let mut estado = Value::Null;
    for _ in 0..TOPE_DE_ESPERA_EN_SEGUNDOS {
        estado =
            conversar(sesion, &[json!({"accion":"esperar","segundos":1})])[0]["estado"].clone();
        if listo(&estado) {
            break;
        }
    }
    estado
}

/// «Eliminar del disco» confirmado en la inspección no borra la carpeta: queda anotado como
/// simulado (el motor de prueba haría fallar la prueba si llegara a borrar). Se espera a que el
/// diálogo y el borrado simulado lleguen, sin un tiempo fijo: con uno de un segundo falló una vez
/// de unas veintitrés en Windows.
#[test]
fn eliminar_del_disco_en_la_inspeccion_solo_se_simula() {
    let carpeta = Carpeta::nueva();
    let proyecto = carpeta.0.join("proyecto");
    std::fs::create_dir_all(&proyecto).unwrap();
    let mut sesion = sesion_en(&carpeta);
    let respuestas = conversar(
        &mut sesion,
        &[
            json!({"accion":inspeccion::ACCION_RESPONDER_SELECTOR,"ruta":"proyecto"}),
            json!({"accion":"clic","etiqueta":textos::BOTON_AGREGAR}),
            json!({"accion":"esperar","segundos":1}),
            json!({"accion":"clic","etiqueta":"proyecto"}),
            json!({"accion":"clic","etiqueta":textos::BOTON_ELIMINAR}),
        ],
    );
    assert!(
        respuestas[3]["estado"]["aplicacion"]["seleccion"].is_string(),
        "{}",
        respuestas[3]
    );
    // El diálogo entra con una animación: hasta que acaba, su «Sí» no está.
    let con_dialogo = esperar_hasta(&mut sesion, |estado| {
        etiquetas(estado).iter().any(|e| e == textos::BOTON_SI)
    });
    assert!(
        etiquetas(&con_dialogo)
            .iter()
            .any(|e| e == textos::BOTON_SI),
        "no apareció el diálogo: {con_dialogo}"
    );
    let confirmado = conversar(
        &mut sesion,
        &[json!({"accion":"clic","etiqueta":textos::BOTON_SI})],
    );
    assert_eq!(confirmado[0]["ok"], true, "{}", confirmado[0]);
    let simulado = |estado: &Value| {
        estado["aplicacion"]["simuladas"]
            .to_string()
            .contains("borrar")
    };
    let tras_el_si = if simulado(&confirmado[0]["estado"]) {
        confirmado[0]["estado"].clone()
    } else {
        esperar_hasta(&mut sesion, simulado)
    };
    assert!(simulado(&tras_el_si), "{tras_el_si}");
    assert!(proyecto.is_dir(), "la inspección borró la carpeta");
}

/// Ids de los nodos con esta etiqueta, en el orden del árbol.
fn ids_con_etiqueta(estado: &Value, etiqueta: &str) -> Vec<Value> {
    estado["accesibilidad"]["nodos"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|nodo| nodo["etiqueta"] == etiqueta)
        .map(|nodo| nodo["id"].clone())
        .collect()
}

/// 3.10.0, la ventana entera: al seleccionar un proyecto con canal, la línea del equipo dice
/// quién es el Jefe, leída de su estado.md.
#[test]
fn el_proyecto_con_canal_ensena_su_equipo_en_la_ventana() {
    let carpeta = Carpeta::nueva();
    let canal = carpeta.0.join("proyecto").join(".gestor").join("canal");
    std::fs::create_dir_all(&canal).unwrap();
    std::fs::write(
        canal.join("estado.md"),
        "# Estado\n\n## Papeles\n\n- Jefe de proyecto: Claude 2 (Director, 2026-11-16 13:56; anotado por Claude 2)\n\n## Reservas activas\n\nNinguna.\n\n## Mutaciones vivas\n\nNinguna.\n",
    )
    .unwrap();
    let mut sesion = sesion_en(&carpeta);
    let respuestas = conversar(
        &mut sesion,
        &[
            json!({"accion":inspeccion::ACCION_RESPONDER_SELECTOR,"ruta":"proyecto"}),
            json!({"accion":"clic","etiqueta":textos::BOTON_AGREGAR}),
            json!({"accion":"esperar","segundos":1}),
            json!({"accion":"clic","etiqueta":"proyecto"}),
        ],
    );
    // Un texto suelto de egui llega a la accesibilidad como valor de un nodo de rol Label, que
    // lleva además un hijo TextRun con el mismo texto: se cuentan solo los Label.
    let equipo: Vec<String> = respuestas[3]["estado"]["accesibilidad"]["nodos"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|nodo| nodo["rol"] == "Label")
        .filter_map(|nodo| nodo["valor"].as_str())
        .filter(|texto| texto.starts_with("Equipo"))
        .map(str::to_owned)
        .collect();
    assert_eq!(equipo.len(), 1, "{}", respuestas[3]);
    assert!(equipo[0].contains("Jefe: Claude 2"), "{equipo:?}");
}

/// Quitar un agente en la ventana entera: «Quitar» de la pestaña Agentes pide confirmación; con «No»
/// no cambia nada y con «Sí» el agente sale de la lista.
#[test]
fn quitar_un_agente_pide_confirmacion_y_lo_saca_de_la_lista() {
    let carpeta = Carpeta::nueva();
    let mut sesion = sesion_en(&carpeta);
    let antes = conversar(
        &mut sesion,
        &[json!({"accion":"clic","etiqueta":textos::PESTANA_AGENTES})],
    );
    assert_eq!(antes[0]["estado"]["aplicacion"]["pestana"], "agentes");
    let botones = ids_con_etiqueta(&antes[0]["estado"], textos::BOTON_QUITAR_AGENTE);
    assert!(!botones.is_empty(), "{}", antes[0]);

    let con_no = conversar(
        &mut sesion,
        &[
            json!({"accion":"clic","id":botones[0]}),
            json!({"accion":"esperar","segundos":1}),
            json!({"accion":"clic","etiqueta":textos::BOTON_NO}),
        ],
    );
    assert_eq!(
        con_no[1]["estado"]["aplicacion"]["dialogo"],
        textos::TITULO_QUITAR_AGENTE,
        "{}",
        con_no[1]
    );
    assert_eq!(
        ids_con_etiqueta(&con_no[2]["estado"], textos::BOTON_QUITAR_AGENTE).len(),
        botones.len()
    );

    let con_si = conversar(
        &mut sesion,
        &[
            json!({"accion":"clic","id":botones[0]}),
            json!({"accion":"esperar","segundos":1}),
            json!({"accion":"clic","etiqueta":textos::BOTON_SI}),
            json!({"accion":"esperar","segundos":1}),
        ],
    );
    assert_eq!(
        con_si[3]["estado"]["aplicacion"]["dialogo"],
        Value::Null,
        "{}",
        con_si[3]
    );
    assert_eq!(
        ids_con_etiqueta(&con_si[3]["estado"], textos::BOTON_QUITAR_AGENTE).len(),
        botones.len() - 1,
        "{}",
        con_si[3]
    );
}

/// Ruta del proyecto de la tabla cuyo nombre es `nombre`, según el estado propio.
fn ruta_del_proyecto(estado: &Value, nombre: &str) -> String {
    estado["aplicacion"]["proyectos"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .find(|ruta| Path::new(ruta).file_name().is_some_and(|f| f == nombre))
        .unwrap_or_else(|| panic!("no hay proyecto {nombre}: {estado}"))
        .to_owned()
}

/// Texto pintado igual a `texto`, con su rectángulo: la celda de la ruta en la tabla.
fn texto_pintado<'a>(estado: &'a Value, texto: &str) -> &'a Value {
    estado["textos"]
        .as_array()
        .unwrap()
        .iter()
        .find(|pintado| pintado["texto"] == texto)
        .unwrap_or_else(|| panic!("no se pintó {texto}: {estado}"))
}

/// Píxeles RGBA de un PNG del codificador de inspeccion-egui: un solo IDAT o varios, con DEFLATE
/// en bloques almacenados (RFC 1951, 3.2.4) y filtro «ninguno» en cada fila. Devuelve el ancho y
/// los bytes RGBA.
fn pixeles_del_png(bytes: &[u8]) -> (usize, Vec<u8>) {
    let mut posicion = 8;
    let mut ancho = 0;
    let mut zlib = Vec::new();
    while posicion + 8 <= bytes.len() {
        let largo = u32::from_be_bytes(bytes[posicion..posicion + 4].try_into().unwrap()) as usize;
        let tipo = &bytes[posicion + 4..posicion + 8];
        let datos = &bytes[posicion + 8..posicion + 8 + largo];
        if tipo == b"IHDR" {
            ancho = u32::from_be_bytes(datos[0..4].try_into().unwrap()) as usize;
        } else if tipo == b"IDAT" {
            zlib.extend_from_slice(datos);
        }
        posicion += 12 + largo;
    }
    let mut crudo = Vec::new();
    let mut cursor = 2;
    loop {
        let cabecera = zlib[cursor];
        let largo = u16::from_le_bytes([zlib[cursor + 1], zlib[cursor + 2]]) as usize;
        crudo.extend_from_slice(&zlib[cursor + 5..cursor + 5 + largo]);
        cursor += 5 + largo;
        if cabecera & 1 == 1 {
            break;
        }
    }
    let fila = 1 + ancho * 4;
    let rgba = crudo
        .chunks(fila)
        .flat_map(|linea| linea[1..].to_vec())
        .collect();
    (ancho, rgba)
}

/// Color del píxel de la captura en el punto `(x, y)` de la interfaz.
fn color_en(rgba: &[u8], ancho: usize, escala: f64, x: f64, y: f64) -> [u8; 3] {
    let columna = (x * escala).round() as usize;
    let fila = (y * escala).round() as usize;
    let indice = (fila * ancho + columna) * 4;
    [rgba[indice], rgba[indice + 1], rgba[indice + 2]]
}

/// 3.11.0: un clic en la ruta selecciona el proyecto, y su fila entera, no solo el nombre, se
/// pinta con el color de selección; la otra fila, no.
#[test]
fn la_fila_seleccionada_se_resalta_entera() {
    let carpeta = Carpeta::nueva();
    for nombre in ["uno", "dos"] {
        std::fs::create_dir_all(carpeta.0.join(nombre)).unwrap();
    }
    let mut sesion = sesion_en(&carpeta);
    let agregadas = conversar(
        &mut sesion,
        &[
            json!({"accion":"tamano_pantalla","ancho":ANCHO_PARA_TODA_LA_FILA,"alto":ALTO_DE_LA_PANTALLA}),
            json!({"accion":inspeccion::ACCION_RESPONDER_SELECTOR,"ruta":"uno"}),
            json!({"accion":"clic","etiqueta":textos::BOTON_AGREGAR}),
            json!({"accion":"esperar","segundos":1}),
            json!({"accion":inspeccion::ACCION_RESPONDER_SELECTOR,"ruta":"dos"}),
            json!({"accion":"clic","etiqueta":textos::BOTON_AGREGAR}),
            json!({"accion":"esperar","segundos":1}),
        ],
    );
    let ruta_de_dos = ruta_del_proyecto(&agregadas[6]["estado"], "dos");
    let celda_de_dos = texto_pintado(&agregadas[6]["estado"], &ruta_de_dos);
    let tras_el_clic = conversar(
        &mut sesion,
        &[
            json!({"accion":"clic","x":celda_de_dos["rect"]["centro"]["x"],"y":celda_de_dos["rect"]["centro"]["y"]}),
            json!({"accion":"esperar","segundos":1}),
            json!({"accion":"captura","archivo":"fila.png"}),
        ],
    );
    let estado = &tras_el_clic[1]["estado"];
    assert_eq!(
        estado["aplicacion"]["seleccion"], ruta_de_dos,
        "el clic en la ruta no seleccionó"
    );

    let (ancho, rgba) = pixeles_del_png(&std::fs::read(carpeta.0.join("fila.png")).unwrap());
    let escala = ancho as f64 / estado["pantalla"]["ancho"].as_f64().unwrap();
    let seleccion_esperada = gestor_agentes::tema::SELECCION_DE_FILA;
    let esperado = [
        seleccion_esperada.r(),
        seleccion_esperada.g(),
        seleccion_esperada.b(),
    ];
    // Se mira el hueco entre la columna de la ruta y la siguiente, a la altura de cada ruta: ahí
    // solo hay fondo de fila, sin texto.
    for (final_, elegida) in [("dos", true), ("uno", false)] {
        let ruta = &texto_pintado(estado, &ruta_del_proyecto(estado, final_))["rect"];
        let x = ruta["x1"].as_f64().unwrap() + 4.0;
        let y = ruta["centro"]["y"].as_f64().unwrap();
        let color = color_en(&rgba, ancho, escala, x, y);
        assert_eq!(
            color == esperado,
            elegida,
            "fila {final_}: color {color:?}, selección {esperado:?}"
        );
    }

    // El nombre elegido va en blanco. Al fundirse con el morado de la fila, el blanco sube el rojo
    // más que el azul y el texto normal (cdd6f4), al revés: en el píxel más tapado por la letra,
    // rojo menos azul pasa del de la fila si la letra es blanca y se queda por debajo si no.
    let nombre = &texto_pintado(estado, "dos")["rect"];
    let medida = |eje: &str| nombre[eje].as_f64().unwrap();
    let mut mas_tapado = esperado;
    for fila in (medida("y0") * escala) as usize..(medida("y1") * escala) as usize {
        for columna in (medida("x0") * escala) as usize..(medida("x1") * escala) as usize {
            let indice = (fila * ancho + columna) * 4;
            if rgba[indice + 1] > mas_tapado[1] {
                mas_tapado = [rgba[indice], rgba[indice + 1], rgba[indice + 2]];
            }
        }
    }
    let rojo_menos_azul = |color: [u8; 3]| i16::from(color[0]) - i16::from(color[2]);
    assert!(
        mas_tapado[1] > esperado[1] && rojo_menos_azul(mas_tapado) > rojo_menos_azul(esperado),
        "el nombre elegido no va en blanco: píxel {mas_tapado:?} sobre {esperado:?}"
    );
    // Junto al nombre, dentro de su celda, el fondo es el mismo morado de la fila: la celda del
    // nombre no pinta encima un recuadro de otro color.
    let junto_al_nombre = color_en(
        &rgba,
        ancho,
        escala,
        medida("x0") - 2.0,
        medida("y0").midpoint(medida("y1")),
    );
    assert_eq!(
        junto_al_nombre, esperado,
        "la celda del nombre elegido tiene otro fondo que su fila"
    );
}

/// 3.11.0: el texto de la ruta y de la fecha se puede marcar arrastrando para copiarlo, y en la
/// fila elegida lo marcado se pinta con el fondo de selección general, distinto del morado de la
/// fila.
#[test]
fn el_texto_de_la_fila_elegida_se_marca_y_se_distingue() {
    let carpeta = Carpeta::nueva();
    std::fs::create_dir_all(carpeta.0.join("uno")).unwrap();
    let mut sesion = sesion_en(&carpeta);
    let agregada = conversar(
        &mut sesion,
        &[
            json!({"accion":"tamano_pantalla","ancho":ANCHO_PARA_TODA_LA_FILA,"alto":ALTO_DE_LA_PANTALLA}),
            json!({"accion":inspeccion::ACCION_RESPONDER_SELECTOR,"ruta":"uno"}),
            json!({"accion":"clic","etiqueta":textos::BOTON_AGREGAR}),
            json!({"accion":"esperar","segundos":1}),
        ],
    );
    let ruta = ruta_del_proyecto(&agregada[3]["estado"], "uno");
    let centro = texto_pintado(&agregada[3]["estado"], &ruta)["rect"]["centro"].clone();
    conversar(
        &mut sesion,
        &[
            json!({"accion":"clic","x":centro["x"],"y":centro["y"]}),
            json!({"accion":"esperar","segundos":1}),
        ],
    );
    // La ruta y la fecha, las dos celdas de texto largo de la fila elegida.
    for (posicion, celda) in ["ruta", "fecha"].into_iter().enumerate() {
        let estado_previo = conversar(&mut sesion, &[json!({"accion":"estado"})]);
        let rect =
            celdas_desde_la_ruta(&estado_previo[0]["estado"], &ruta)[posicion]["rect"].clone();
        let medida = |eje: &str| rect[eje].as_f64().unwrap();
        let altura = medida("y0").midpoint(medida("y1"));
        let archivo = format!("marcada-{celda}.png");
        let marcada = conversar(
            &mut sesion,
            &[
                json!({"accion":"arrastrar","desde":{"x":medida("x0") + 1.0,"y":altura},"hasta":{"x":medida("x1") - 1.0,"y":altura}}),
                json!({"accion":"esperar","segundos":1}),
                json!({"accion":"captura","archivo":archivo}),
            ],
        );
        let estado = &marcada[2]["estado"];
        assert_eq!(
            estado["aplicacion"]["seleccion"], ruta,
            "la fila no quedó elegida"
        );
        let (ancho, rgba) = pixeles_del_png(&std::fs::read(carpeta.0.join(&archivo)).unwrap());
        let escala = ancho as f64 / estado["pantalla"]["ancho"].as_f64().unwrap();
        let marcado = gestor_agentes::tema::SUPERFICIE_ALTA;
        let marcado = [marcado.r(), marcado.g(), marcado.b()];
        let mut pixeles_marcados = 0;
        for fila in (medida("y0") * escala) as usize..(medida("y1") * escala) as usize {
            for columna in (medida("x0") * escala) as usize..(medida("x1") * escala) as usize {
                let indice = (fila * ancho + columna) * 4;
                if rgba[indice..indice + 3] == marcado {
                    pixeles_marcados += 1;
                }
            }
        }
        assert!(
            pixeles_marcados > 0,
            "no se ve texto marcado con {marcado:?} en la {celda} de la fila elegida"
        );
    }
}

/// 3.11.0: con el ancho inicial de la ventana y una ruta muy larga, la ruta se acorta y Estado y
/// Quitar caben en la vista; pulsar el estado elige el proyecto, y con el puntero encima de la
/// ruta se ve entera.
#[test]
fn con_una_ruta_larga_estado_y_quitar_caben_en_la_ventana() {
    let larga =
        "una-carpeta-con-un-nombre-muy-largo-para-que-su-ruta-no-quepa-en-la-tabla-".repeat(2);
    let relativa = format!("{larga}/largo");
    let carpeta = Carpeta::nueva();
    std::fs::create_dir_all(carpeta.0.join(&relativa)).unwrap();
    let mut sesion = sesion_en(&carpeta);
    let agregada = conversar(
        &mut sesion,
        &[
            json!({"accion":inspeccion::ACCION_RESPONDER_SELECTOR,"ruta":relativa}),
            json!({"accion":"clic","etiqueta":textos::BOTON_AGREGAR}),
            json!({"accion":"esperar","segundos":1}),
        ],
    );
    let estado = &agregada[2]["estado"];
    let ancho_de_la_pantalla = estado["pantalla"]["ancho"].as_f64().unwrap();
    let nombre = &texto_pintado(estado, "largo")["rect"];
    let altura = nombre["centro"]["y"].as_f64().unwrap();
    let mut celdas: Vec<&Value> = estado["textos"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|texto| {
            (texto["rect"]["centro"]["y"].as_f64().unwrap() - altura).abs() < 2.0
                && texto["rect"]["x0"].as_f64().unwrap() > nombre["x1"].as_f64().unwrap()
        })
        .collect();
    celdas.sort_by(|a, b| {
        a["rect"]["x0"]
            .as_f64()
            .unwrap()
            .total_cmp(&b["rect"]["x0"].as_f64().unwrap())
    });
    // Ruta, fecha, estado y Quitar, en ese orden.
    assert_eq!(celdas.len(), 4, "{celdas:?}");
    assert_eq!(celdas[3]["texto"], textos::BOTON_QUITAR);
    // La ruta sale acortada sin invadir la fecha, pero con todo el ancho que le queda, no menos
    // que su mínimo. El texto que se informa es el completo aunque se pinte acortado.
    let ruta = &celdas[0];
    assert!(
        ruta["rect"]["x1"].as_f64().unwrap() <= celdas[1]["rect"]["x0"].as_f64().unwrap(),
        "la ruta invade la fecha: {ruta}"
    );
    let ancho_de_la_ruta =
        ruta["rect"]["x1"].as_f64().unwrap() - ruta["rect"]["x0"].as_f64().unwrap();
    assert!(
        ancho_de_la_ruta >= f64::from(gestor_agentes::tema::ANCHO_MINIMO_DE_LA_RUTA_EN_LA_TABLA),
        "la ruta solo mide {ancho_de_la_ruta} puntos"
    );
    for celda in &celdas {
        assert!(
            celda["rect"]["x1"].as_f64().unwrap() <= ancho_de_la_pantalla,
            "{} queda fuera de los {ancho_de_la_pantalla} puntos de la ventana",
            celda["texto"]
        );
    }
    let centro = &celdas[2]["rect"]["centro"];
    let elegida = conversar(
        &mut sesion,
        &[
            json!({"accion":"clic","x":centro["x"],"y":centro["y"]}),
            json!({"accion":"esperar","segundos":1}),
        ],
    );
    assert_eq!(
        elegida[1]["estado"]["aplicacion"]["seleccion"],
        ruta_del_proyecto(&elegida[1]["estado"], "largo"),
        "el clic en el estado no eligió el proyecto de la ruta larga"
    );

    // Con el puntero encima, la ruta acortada se ve entera en un globo: su texto completo se pinta
    // una vez más.
    let ruta = ruta_del_proyecto(&elegida[1]["estado"], "largo");
    let veces_pintada = |estado: &Value| {
        estado["textos"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|texto| texto["texto"] == ruta.as_str())
            .count()
    };
    let antes = veces_pintada(&elegida[1]["estado"]);
    let encima = &celdas[0]["rect"]["centro"];
    let con_el_puntero = conversar(
        &mut sesion,
        &[json!({"accion":"pasar_por_encima","x":encima["x"],"y":encima["y"],"segundos":2})],
    );
    assert_eq!(
        veces_pintada(&con_el_puntero[0]["estado"]),
        antes + 1,
        "con el puntero encima no aparece la ruta entera"
    );
}

/// Textos pintados en la fila de la tabla cuya ruta es `ruta`, de izquierda a derecha y desde la
/// propia ruta: ruta, fecha, estado y el botón Quitar.
fn celdas_desde_la_ruta<'a>(estado: &'a Value, ruta: &str) -> Vec<&'a Value> {
    let celda_de_la_ruta = texto_pintado(estado, ruta);
    let altura = celda_de_la_ruta["rect"]["centro"]["y"].as_f64().unwrap();
    let inicio = celda_de_la_ruta["rect"]["x0"].as_f64().unwrap();
    let mut celdas: Vec<&Value> = estado["textos"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|texto| {
            (texto["rect"]["centro"]["y"].as_f64().unwrap() - altura).abs() < 2.0
                && texto["rect"]["x0"].as_f64().unwrap() >= inicio
        })
        .collect();
    celdas.sort_by(|a, b| {
        a["rect"]["x0"]
            .as_f64()
            .unwrap()
            .total_cmp(&b["rect"]["x0"].as_f64().unwrap())
    });
    celdas
}

/// 3.11.0: pulsar la fecha o el estado de una fila también elige su proyecto, alternando de fila
/// para que cada clic cambie la selección.
#[test]
fn la_fecha_y_el_estado_tambien_eligen_su_fila() {
    /// Posición de cada columna entre las celdas desde la ruta.
    const FECHA: usize = 1;
    const ESTADO: usize = 2;
    let carpeta = Carpeta::nueva();
    for nombre in ["uno", "dos"] {
        std::fs::create_dir_all(carpeta.0.join(nombre)).unwrap();
    }
    let mut sesion = sesion_en(&carpeta);
    let mut respuestas = conversar(
        &mut sesion,
        &[
            json!({"accion":"tamano_pantalla","ancho":ANCHO_PARA_TODA_LA_FILA,"alto":ALTO_DE_LA_PANTALLA}),
            json!({"accion":inspeccion::ACCION_RESPONDER_SELECTOR,"ruta":"uno"}),
            json!({"accion":"clic","etiqueta":textos::BOTON_AGREGAR}),
            json!({"accion":"esperar","segundos":1}),
            json!({"accion":inspeccion::ACCION_RESPONDER_SELECTOR,"ruta":"dos"}),
            json!({"accion":"clic","etiqueta":textos::BOTON_AGREGAR}),
            json!({"accion":"esperar","segundos":1}),
        ],
    );
    for (nombre, columna) in [
        ("uno", FECHA),
        ("dos", ESTADO),
        ("uno", ESTADO),
        ("dos", FECHA),
    ] {
        let estado = &respuestas.last().unwrap()["estado"];
        let ruta = ruta_del_proyecto(estado, nombre);
        let celda = celdas_desde_la_ruta(estado, &ruta)[columna]["rect"]["centro"].clone();
        respuestas = conversar(
            &mut sesion,
            &[
                json!({"accion":"clic","x":celda["x"],"y":celda["y"]}),
                json!({"accion":"esperar","segundos":1}),
            ],
        );
        assert_eq!(
            respuestas[1]["estado"]["aplicacion"]["seleccion"], ruta,
            "el clic en la columna {columna} de {nombre} no la eligió"
        );
    }
}
