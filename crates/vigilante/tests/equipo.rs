//! Barreras de --equipo y de sesion.json : el papel sale de «## Papeles», el
//! estado de la sesión se dice aparte, un vivo.json ausente con el proceso del agente vivo no es
//! «sin sesión», y el vigilante anota el proceso de la herramienta del agente al arrancar.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, missing_docs)]

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use canal::identidad::Identidad;
use vigilante::ejecucion::{self, Contexto};
use vigilante::equipo::{self, estado_de_la_sesion, EstadoDeLaSesion, RastroDelAgente};
use vigilante::opciones::{self, ProcesoMarcado};
use vigilante::procesos::{DatosDeProceso, Procesos};
use vigilante::vivo;

static CONTADOR: AtomicU64 = AtomicU64::new(0);

/// Carpeta .gestor/ temporal; se borra al salir de ámbito.
struct Gestor {
    raiz: PathBuf,
}

impl Gestor {
    fn new() -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let numero = CONTADOR.fetch_add(1, Ordering::Relaxed);
        let raiz = std::env::temp_dir().join(format!(
            "gestor-equipo-{}-{nanos}-{numero}",
            std::process::id()
        ));
        fs::create_dir_all(raiz.join(".gestor/canal")).unwrap();
        Self { raiz }
    }

    fn ruta(&self) -> PathBuf {
        self.raiz.join(".gestor")
    }

    fn escribir(&self, relativa: &str, texto: &str) {
        let ruta = self.ruta().join(relativa);
        fs::create_dir_all(ruta.parent().unwrap()).unwrap();
        fs::write(ruta, texto).unwrap();
    }

    fn leer(&self, relativa: &str) -> Option<String> {
        fs::read_to_string(self.ruta().join(relativa)).ok()
    }
}

impl Drop for Gestor {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.raiz);
    }
}

/// Tabla fija de procesos.
#[derive(Default)]
struct Tabla(BTreeMap<u32, DatosDeProceso>);

impl Tabla {
    fn con(mut self, pid: u32, padre: Option<u32>, nombre: &str, arranque: u64) -> Self {
        self.0.insert(
            pid,
            DatosDeProceso {
                pid,
                padre,
                arranque,
                nombre: nombre.to_owned(),
                ejecutable: None,
            },
        );
        self
    }
}

impl Procesos for Tabla {
    fn datos(&mut self, pid: u32) -> Option<DatosDeProceso> {
        self.0.get(&pid).cloned()
    }
}

const fn marcado(pid: u32, arranque: u64) -> ProcesoMarcado {
    ProcesoMarcado { pid, arranque }
}

#[test]
fn el_estado_de_la_sesion_distingue_cuatro_casos() {
    let vivos = [marcado(1, 10), marcado(2, 20)];
    let mut esta_vivo = |proceso: ProcesoMarcado| vivos.contains(&proceso);
    let caso = |vigilante, sesion| RastroDelAgente { vigilante, sesion };
    assert_eq!(
        estado_de_la_sesion(caso(Some(marcado(1, 10)), None), &mut esta_vivo),
        EstadoDeLaSesion::Vigilando
    );
    // Sin vivo.json (el vigilante --hasta-cambio lo borra en cada aviso) pero con la herramienta
    // viva: la sesión está abierta.
    assert_eq!(
        estado_de_la_sesion(caso(None, Some(marcado(2, 20))), &mut esta_vivo),
        EstadoDeLaSesion::AbiertaSinVigilante
    );
    // Un vivo.json de un vigilante muerto no cuenta como vigilando.
    assert_eq!(
        estado_de_la_sesion(
            caso(Some(marcado(1, 99)), Some(marcado(2, 20))),
            &mut esta_vivo
        ),
        EstadoDeLaSesion::AbiertaSinVigilante
    );
    assert_eq!(
        estado_de_la_sesion(caso(None, Some(marcado(2, 21))), &mut esta_vivo),
        EstadoDeLaSesion::Cerrada
    );
    assert_eq!(
        estado_de_la_sesion(caso(None, None), &mut esta_vivo),
        EstadoDeLaSesion::SinRastro
    );
}

#[test]
fn sesion_json_se_escribe_y_se_vuelve_a_leer() {
    let identidad = Identidad::leer("Claude 1").unwrap();
    let texto = vivo::texto_de_sesion(&identidad, marcado(4321, 1_796_074_032), 1_796_074_040);
    assert_eq!(
        vivo::proceso_anotado(&texto),
        Some(marcado(4321, 1_796_074_032))
    );
    let de_vivo = r#"{"identidad":"Claude 2","pid":65140,"arranque":1796074019,"modo":"hasta-cambio","desde":1796074019}"#;
    assert_eq!(
        vivo::proceso_anotado(de_vivo),
        Some(marcado(65140, 1_796_074_019))
    );
    assert_eq!(vivo::proceso_anotado(""), None);
    assert_eq!(vivo::proceso_anotado(r#"{"pid":"x","arranque":1}"#), None);
}

#[test]
fn el_informe_da_el_papel_y_el_estado_de_cada_uno_por_separado() {
    let gestor = Gestor::new();
    gestor.escribir(
        "canal/estado.md",
        "# Estado\n\n## Papeles\n\n\
         - Jefe de proyecto: Claude 2 (Director, 2026-11-16 13:56)\n\
         - Ayudantes: Gemini 1 (Director, 2026-11-13 12:22), Codex 1 (Director, 2026-11-13 12:22)\n\
         - Claude 1, 2026-11-30 22:26:46: **ayudante** (elegido por el Director en Gestor Agentes al lanzarlo).\n",
    );
    let identidad = |texto| Identidad::leer(texto).unwrap();
    gestor.escribir(
        "claude2/vigilante/vivo.json",
        &vivo::texto_de_sesion(&identidad("Claude 2"), marcado(10, 100), 1),
    );
    gestor.escribir(
        "claude1/vigilante/sesion.json",
        &vivo::texto_de_sesion(&identidad("Claude 1"), marcado(20, 200), 1),
    );
    gestor.escribir(
        "gemini1/vigilante/sesion.json",
        &vivo::texto_de_sesion(&identidad("Gemini 1"), marcado(30, 300), 1),
    );
    gestor.escribir(
        "canal/claude1.md",
        "LATIDO: 2026-11-30 22:32:02\n\nx\n\nLATIDO: 2026-11-30 22:33:00\n",
    );
    let mut procesos =
        Tabla::default()
            .con(10, None, "gestor-vigilante", 100)
            .con(20, None, "claude.exe", 200);

    let lineas = equipo::informe(&gestor.ruta(), &mut procesos);

    assert_eq!(
        lineas,
        [
            "EQUIPO: Jefe de proyecto: Claude 2 (anotado 2026-11-16 13:56:00); vigilando; sin LATIDO",
            "EQUIPO: ayudante: Gemini 1 (anotado 2026-11-13 12:22:00); sesión cerrada; sin LATIDO; sin encargos del Jefe",
            "EQUIPO: ayudante: Codex 1 (anotado 2026-11-13 12:22:00); sin rastro de sesión; sin LATIDO; sin encargos del Jefe",
            "EQUIPO: ayudante: Claude 1 (anotado 2026-11-30 22:26:46); sesión abierta sin vigilante; último LATIDO 2026-11-30 22:33:00; sin encargos del Jefe",
            "EQUIPO: aviso: Claude 1 tiene la sesión abierta y ningún encargo del Jefe: repártele trabajo",
        ]
    );
}

#[test]
fn sin_ayudantes_anotados_se_pregunta_al_director() {
    let gestor = Gestor::new();
    gestor.escribir(
        "canal/estado.md",
        "# Estado\n\n## Papeles\n\n- Jefe de proyecto: sin asignar\n- Ayudantes: ninguno anotado\n",
    );
    let lineas = equipo::informe(&gestor.ruta(), &mut Tabla::default());
    assert_eq!(
        lineas,
        [
            "EQUIPO: ningún Jefe de proyecto anotado en ## Papeles: el papel lo decide el Director",
            "EQUIPO: ningún ayudante anotado en ## Papeles: pregunta al Director quién es",
        ]
    );
}

#[test]
fn el_vigilante_anota_el_proceso_de_la_herramienta_y_equipo_no_anota_nada() {
    let gestor = Gestor::new();
    gestor.escribir("canal/estado.md", "# Estado\n");
    gestor.escribir("canal/claude2.md", "# Bandeja de Claude 2\n");
    let propio = std::process::id();
    let mut procesos = Tabla::default()
        .con(propio, Some(900), "gestor-vigilante", 1)
        .con(900, Some(901), "bash", 2)
        .con(901, Some(902), "claude.exe", 77)
        .con(902, None, "powershell.exe", 3);
    let contexto = Contexto {
        gestor: gestor.ruta(),
        identidad: Identidad::leer("Claude 2").unwrap(),
    };
    let mut salida = Vec::new();

    let equipo_pedido = opciones::interpretar(&["--equipo".to_owned()]).unwrap();
    assert_eq!(
        ejecucion::ejecutar(&contexto, &equipo_pedido, &mut procesos, &mut salida),
        0
    );
    assert_eq!(gestor.leer("claude2/vigilante/sesion.json"), None);

    let una_vez = opciones::interpretar(&["--una-vez".to_owned()]).unwrap();
    assert_eq!(
        ejecucion::ejecutar(&contexto, &una_vez, &mut procesos, &mut salida),
        0
    );
    let sesion = gestor
        .leer("claude2/vigilante/sesion.json")
        .expect("sesion.json escrito");
    assert_eq!(vivo::proceso_anotado(&sesion), Some(marcado(901, 77)));
}

/// Con un encargo del Jefe en su bandeja, el ayudante en sesión no da aviso y se ve la hora.
#[test]
fn un_ayudante_con_encargo_del_jefe_no_da_aviso() {
    let gestor = Gestor::new();
    gestor.escribir(
        "canal/estado.md",
        "# Estado

## Papeles

         - Jefe de proyecto: Claude 2 (Director, 2026-11-16 13:56)
         - Claude 1, 2026-11-30 22:26:46: **ayudante**
",
    );
    gestor.escribir(
        "canal/claude2.md",
        "LATIDO: 2026-11-30 22:45:59

Para Claude 1 — TAREA-31-P5, el pendiente 5.
",
    );
    let identidad = Identidad::leer("Claude 1").unwrap();
    gestor.escribir(
        "claude1/vigilante/sesion.json",
        &vivo::texto_de_sesion(&identidad, marcado(20, 200), 1),
    );
    let mut procesos = Tabla::default().con(20, None, "claude.exe", 200);

    let lineas = equipo::informe(&gestor.ruta(), &mut procesos);

    assert_eq!(
        lineas[1],
        "EQUIPO: ayudante: Claude 1 (anotado 2026-11-30 22:26:46); sesión abierta sin vigilante; sin LATIDO; último encargo del Jefe 2026-11-30 22:45:59; abiertos 1"
    );
    assert_eq!(lineas.len(), 2, "{lineas:?}");
}

/// Sin sesión no se avisa aunque no tenga encargos; un encargo sin LATIDO va «sin hora».
#[test]
fn el_ultimo_encargo_y_el_aviso_solo_con_sesion() {
    let yo = Identidad::leer("Gemini 1").unwrap();
    assert_eq!(
        equipo::ultimo_encargo(
            "Para Gemini 1 — algo
",
            &yo
        )
        .as_deref(),
        Some("sin hora")
    );
    assert_eq!(
        equipo::ultimo_encargo(
            "LATIDO: 2026-11-30 10:00:00
Para Gemini 1 — uno

LATIDO: 2026-11-30 11:00:00
Para Gemini 1 — dos
",
            &yo
        )
        .as_deref(),
        Some("2026-11-30 11:00:00")
    );
    assert_eq!(
        equipo::ultimo_encargo(
            "Para Codex 1 — otro
",
            &yo
        ),
        None
    );
}

/// El Jefe se entera de que el equipo de «## Papeles» cambia; un ayudante, no.
#[test]
fn un_ayudante_nuevo_en_papeles_despierta_al_jefe_y_a_nadie_mas() {
    let jefe = Identidad::leer("Claude 2").unwrap();
    let ayudante = Identidad::leer("Claude 1").unwrap();
    let papeles = "# Estado

## Papeles

- Jefe de proyecto: Claude 2 (Director, 2026-11-16 13:56)
                   - Claude 1, 2026-11-30 22:26:46: **ayudante**
";
    let con_otro = format!(
        "{papeles}- Gemini 1, 2026-11-30 23:00:00: **ayudante**
"
    );
    let antes = vec![("estado.md".to_owned(), papeles.to_owned())];
    let despues = vec![("estado.md".to_owned(), con_otro)];

    let visto = vigilante::pasada::primera(&antes, &jefe);
    assert!(visto.equipo.is_some());
    let resultado = vigilante::pasada::comparar(&visto, &despues, &jefe, "");
    assert!(resultado.cambios[0].equipo);
    assert!(resultado.hay_etiquetas());
    assert_eq!(
        resultado.cambios[0].linea(&jefe),
        "CANAL: ha cambiado .gestor/canal/estado.md [EQUIPO CAMBIADO: ejecuta --equipo]"
    );
    assert_eq!(
        vigilante::avisos::Lote::de_resultado(&resultado).etiquetas,
        "equipo"
    );

    let visto_ayudante = vigilante::pasada::primera(&antes, &ayudante);
    assert_eq!(visto_ayudante.equipo, None);
    let del_ayudante = vigilante::pasada::comparar(&visto_ayudante, &despues, &ayudante, "");
    assert!(!del_ayudante.hay_etiquetas(), "{:?}", del_ayudante.cambios);

    // Otro cambio de estado.md, sin tocar los papeles: sin etiqueta.
    let otra_nota = vec![(
        "estado.md".to_owned(),
        format!(
            "{papeles}
## Reservas activas

- x
"
        ),
    )];
    let sin_equipo = vigilante::pasada::comparar(&visto, &otra_nota, &jefe, "");
    assert!(!sin_equipo.cambios[0].equipo);
    assert!(!sin_equipo.hay_etiquetas());
}

/// La huella del equipo se guarda y se vuelve a leer.
#[test]
fn el_recuerdo_guarda_la_huella_del_equipo() {
    let carpeta = std::env::temp_dir().join(format!(
        "gestor-recuerdo-equipo-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos())
    ));
    let visto = vigilante::pasada::Visto {
        equipo: Some(0xabc),
        ..Default::default()
    };
    vigilante::recuerdo::guardar(&carpeta, &visto).unwrap();
    let leido = vigilante::recuerdo::leer(&carpeta).unwrap();
    let _ = std::fs::remove_dir_all(&carpeta);
    assert_eq!(leido.equipo, Some(0xabc));
}

/// Con todos sus encargos de la sesión cerrados con «HECHO», el
/// ayudante en sesión vuelve a dar aviso; con uno abierto, no.
#[test]
fn un_ayudante_con_todo_cerrado_vuelve_a_dar_aviso() {
    let jefe = "LATIDO: 2026-11-30 22:45:59\n\nPara Claude 1 — TAREA-31-P5, el pendiente 5.\n\n\
                LATIDO: 2026-11-30 23:00:00\n\nPara Claude 1 — revisa la guía.\n";
    let yo = Identidad::leer("Claude 1").unwrap();
    let anotado = Some("2026-11-30 22:26:46");
    assert_eq!(
        equipo::encargos_de_la_sesion(jefe, &yo, anotado, ""),
        (Some("2026-11-30 23:00:00".to_owned()), 2)
    );
    let uno = "LATIDO: 2026-11-30 23:30:00\n\nHECHO 23:30:00: TAREA-31-P5, puertas en verde.\n";
    assert_eq!(
        equipo::encargos_de_la_sesion(jefe, &yo, anotado, uno).1,
        1,
        "el encargo sin etiqueta sigue abierto: el HECHO con etiqueta no lo cierra"
    );
    let los_dos = format!("{uno}\nLATIDO: 2026-11-30 23:40:00\n\nHECHO 23:40:00: guía revisada.\n");
    assert_eq!(
        equipo::encargos_de_la_sesion(jefe, &yo, anotado, &los_dos).1,
        0
    );
    // Un HECHO anterior al encargo no lo cierra.
    let antiguo = "LATIDO: 2026-11-30 22:00:00\n\nHECHO 22:00:00: TAREA-31-P5\n";
    assert_eq!(
        equipo::encargos_de_la_sesion(jefe, &yo, anotado, antiguo).1,
        2
    );

    let gestor = Gestor::new();
    gestor.escribir(
        "canal/estado.md",
        "# Estado\n\n## Papeles\n\n\
         - Jefe de proyecto: Claude 2 (Director, 2026-11-16 13:56)\n\
         - Claude 1, 2026-11-30 22:26:46: **ayudante**\n",
    );
    gestor.escribir("canal/claude2.md", jefe);
    gestor.escribir("canal/claude1.md", &los_dos);
    gestor.escribir(
        "claude1/vigilante/sesion.json",
        &vivo::texto_de_sesion(&yo, marcado(20, 200), 1),
    );
    let mut procesos = Tabla::default().con(20, None, "claude.exe", 200);
    let lineas = equipo::informe(&gestor.ruta(), &mut procesos);
    assert_eq!(
        lineas[2],
        "EQUIPO: aviso: Claude 1 tiene la sesión abierta y todos sus encargos cerrados: repártele trabajo"
    );
}

/// Un encargo anterior a la última anotación del ayudante en
/// «## Papeles» es de otra sesión y no tapa el aviso.
#[test]
fn un_encargo_de_otra_sesion_no_tapa_el_aviso() {
    assert!(equipo::es_de_esta_sesion(
        "2026-11-30 22:45:59",
        Some("2026-11-30 22:26:46")
    ));
    assert!(!equipo::es_de_esta_sesion(
        "2026-11-24 10:00:00",
        Some("2026-11-30 22:26:46")
    ));
    assert!(equipo::es_de_esta_sesion("2026-11-24 10:00:00", None));
    assert!(equipo::es_de_esta_sesion(
        "sin hora",
        Some("2026-11-30 22:26:46")
    ));

    let gestor = Gestor::new();
    gestor.escribir(
        "canal/estado.md",
        "# Estado

## Papeles

         - Jefe de proyecto: Claude 2 (Director, 2026-11-16 13:56)
         - Claude 1, 2026-11-30 22:26:46: **ayudante**
",
    );
    gestor.escribir(
        "canal/claude2.md",
        "LATIDO: 2026-11-24 10:00:00

Para Claude 1 — REVISION-39.
",
    );
    let identidad = Identidad::leer("Claude 1").unwrap();
    gestor.escribir(
        "claude1/vigilante/sesion.json",
        &vivo::texto_de_sesion(&identidad, marcado(20, 200), 1),
    );
    let mut procesos = Tabla::default().con(20, None, "claude.exe", 200);

    let lineas = equipo::informe(&gestor.ruta(), &mut procesos);

    assert_eq!(
        lineas[2],
        "EQUIPO: aviso: Claude 1 tiene la sesión abierta y ningún encargo del Jefe: repártele trabajo"
    );
}
