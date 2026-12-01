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

/// «Eliminar del disco» confirmado en la inspección no borra la carpeta: queda anotado como
/// simulado (el motor de prueba haría fallar la prueba si llegara a borrar).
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
            // El diálogo entra con una animación: sin esperar, su «Sí» aún no está.
            json!({"accion":"esperar","segundos":1}),
            json!({"accion":"clic","etiqueta":textos::BOTON_SI}),
        ],
    );
    assert!(
        respuestas[3]["estado"]["aplicacion"]["seleccion"].is_string(),
        "{}",
        respuestas[3]
    );
    assert_eq!(respuestas[6]["ok"], true, "{}", respuestas[6]);
    let simuladas = respuestas[6]["estado"]["aplicacion"]["simuladas"].to_string();
    assert!(simuladas.contains("borrar"), "{}", respuestas[6]);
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
