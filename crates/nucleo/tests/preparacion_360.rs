//! Barreras de lo que la preparación hace desde la 3.6.0: copiar el ejecutable del vigilante y
//! retirar los guiones anteriores, completar los apartados de estado.md, anotar el papel elegido en
//! la ventana, avisar del código que cita los archivos de reglas y borrar el archivo del legado una
//! vez consolidado.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, missing_docs)]

mod comun;

use comun::{momento_fijo, CarpetaTemporal, Entorno};
use nucleo::instrucciones::marcas;
use nucleo::plantillas;
use nucleo::proyecto::informe::TipoDeCambio;
use nucleo::proyecto::papeles::{self, Papel};
use nucleo::proyecto::{citas_de_reglas, vigilante};

const ESTADO: &str = ".gestor/canal/estado.md";

fn hay_cambio(
    informe: &nucleo::proyecto::informe::InformeDeInicializacion,
    archivo: &str,
    tipo: TipoDeCambio,
) -> bool {
    informe
        .cambios()
        .iter()
        .any(|c| c.archivo == archivo && c.tipo == tipo)
}

// ── Vigilante ──────────────────────────────────────────────

#[test]
fn copia_el_ejecutable_del_vigilante_y_solo_lo_reescribe_si_cambia() {
    let origen = CarpetaTemporal::new();
    origen.escribir_bytes("gestor-vigilante", b"version 1");
    let proyecto = CarpetaTemporal::new();
    let entorno = Entorno::default();
    *entorno.configuracion.vigilante.borrow_mut() = Some(origen.archivo("gestor-vigilante"));
    let relativa = vigilante::ruta_relativa();

    let informe = entorno.inicializar(proyecto.ruta(), None, None);
    assert!(
        hay_cambio(&informe, &relativa, TipoDeCambio::Creado),
        "{:?}",
        informe.cambios()
    );
    assert_eq!(proyecto.leer_bytes(&relativa), b"version 1");

    let informe = entorno.inicializar(proyecto.ruta(), None, None);
    assert!(!informe.cambios().iter().any(|c| c.archivo == relativa));

    origen.escribir_bytes("gestor-vigilante", b"version 2");
    let informe = entorno.inicializar(proyecto.ruta(), None, None);
    assert!(hay_cambio(&informe, &relativa, TipoDeCambio::Actualizado));
    assert_eq!(proyecto.leer_bytes(&relativa), b"version 2");
}

#[test]
fn sin_el_ejecutable_junto_a_la_aplicacion_avisa_y_no_copia() {
    let proyecto = CarpetaTemporal::new();
    let entorno = Entorno::default();
    *entorno.configuracion.vigilante.borrow_mut() = Some(proyecto.archivo("no-existe"));

    let informe = entorno.inicializar(proyecto.ruta(), None, None);
    assert!(
        informe
            .avisos()
            .iter()
            .any(|a| a.contains("gestor-vigilante")),
        "{:?}",
        informe.avisos()
    );
    assert!(!proyecto.existe(&vigilante::ruta_relativa()));
}

#[test]
fn retira_los_guiones_y_las_referencias_del_vigilante_anterior() {
    let proyecto = CarpetaTemporal::new();
    for guion in vigilante::GUIONES_ANTERIORES {
        proyecto.escribir(guion, "viejo");
    }
    proyecto.escribir(".gestor/claude2/canal-visto.txt", "huellas");
    proyecto.escribir(".gestor/codex1/canal-visto/estado.md", "copia");
    proyecto.escribir(".gestor/codex1/tarea-en-curso.md", "se queda");

    let informe = Entorno::default().inicializar(proyecto.ruta(), None, None);
    for guion in vigilante::GUIONES_ANTERIORES {
        assert!(!proyecto.existe(guion), "{guion}");
        assert!(
            hay_cambio(&informe, guion, TipoDeCambio::Borrado),
            "{guion}"
        );
    }
    assert!(!proyecto.existe(".gestor/claude2/canal-visto.txt"));
    assert!(!proyecto.archivo(".gestor/codex1/canal-visto").exists());
    assert_eq!(
        proyecto.leer(".gestor/codex1/tarea-en-curso.md"),
        "se queda"
    );
}

// ── estado.md: apartados y papeles ──────────────────────────

#[test]
fn completa_los_apartados_que_faltan_sin_tocar_lo_demas() {
    let proyecto = CarpetaTemporal::new();
    let previo = "# Estado del proyecto\n\n## Reservas activas\n\n- Claude 2, 2026-11-19 10:00: src/ — algo\n";
    proyecto.escribir(ESTADO, previo);

    let informe = Entorno::default().inicializar(proyecto.ruta(), None, None);
    let estado = proyecto.leer(ESTADO);
    assert!(estado.starts_with(previo.trim_end()), "{estado}");
    assert_eq!(estado.matches("\n## Papeles\n").count(), 1);
    assert_eq!(
        estado.matches("\n## Mutaciones vivas\n\nNinguna.").count(),
        1
    );
    assert_eq!(estado.matches("## Reservas activas").count(), 1);
    assert!(hay_cambio(&informe, ESTADO, TipoDeCambio::Actualizado));

    // La segunda vez no hay nada que añadir.
    let informe = Entorno::default().inicializar(proyecto.ruta(), None, None);
    assert!(!informe.cambios().iter().any(|c| c.archivo == ESTADO));
}

#[test]
fn el_papel_se_anota_al_final_de_su_apartado_y_no_se_repite() {
    let estado = "# Estado\n\n## Papeles\n\n- Jefe de proyecto: Claude 2\n\n## Reservas activas\n\nNinguna.\n\n## Mutaciones vivas\n\nNinguna.\n";
    let nuevo =
        papeles::anotar_papel(estado, "Codex 1", Papel::Ayudante, "2026-11-19 20:00:00").unwrap();
    assert!(nuevo.contains(
        "- Jefe de proyecto: Claude 2\n- Codex 1, 2026-11-19 20:00:00: **ayudante** (elegido por el Director en Gestor Agentes al lanzarlo).\n\n## Reservas activas"
    ), "{nuevo}");
    assert_eq!(
        papeles::papel_anotado_por_gestor(&nuevo, "Codex 1"),
        Some(Papel::Ayudante)
    );
    assert_eq!(
        papeles::anotar_papel(&nuevo, "Codex 1", Papel::Ayudante, "2026-11-19 21:00:00"),
        None
    );

    let jefe =
        papeles::anotar_papel(&nuevo, "Codex 1", Papel::Jefe, "2026-11-19 21:00:00").unwrap();
    assert!(jefe.contains("**Jefe de proyecto**"));
    assert!(jefe.contains("Sustituye a cualquier Jefe anotado antes."));
    assert_eq!(
        papeles::papel_anotado_por_gestor(&jefe, "Codex 1"),
        Some(Papel::Jefe)
    );
    // No confunde a Codex 1 con Codex 12.
    assert_eq!(papeles::papel_anotado_por_gestor(&jefe, "Codex 12"), None);
}

#[test]
fn volver_a_elegir_jefe_tras_un_relevo_se_anota() {
    // Claude 1 Jefe, Claude 2 Jefe y otra vez Claude 1.
    let estado = "# Estado\n\n## Papeles\n\n## Reservas activas\n\nNinguna.\n";
    let uno =
        papeles::anotar_papel(estado, "Claude 1", Papel::Jefe, "2026-11-20 08:00:00").unwrap();
    let dos = papeles::anotar_papel(&uno, "Claude 2", Papel::Jefe, "2026-11-20 08:10:00").unwrap();
    let tres = papeles::anotar_papel(&dos, "Claude 1", Papel::Jefe, "2026-11-20 08:20:00")
        .expect("la tercera elección se pierde");
    let ultima_de_papeles = tres
        .lines()
        .rfind(|linea| linea.contains("**Jefe de proyecto**"))
        .unwrap();
    assert!(
        ultima_de_papeles.starts_with("- Claude 1, 2026-11-20 08:20:00"),
        "{tres}"
    );
    // Sin relevo en medio no se repite.
    assert_eq!(
        papeles::anotar_papel(&tres, "Claude 1", Papel::Jefe, "2026-11-20 08:30:00"),
        None
    );
}

#[test]
fn una_reserva_del_agente_en_otro_apartado_no_releva_su_papel() {
    let estado = "## Papeles\n\n## Reservas activas\n- Codex 1, 2026-11-20 08:05:00: crates/ (verificar)\n\n## Mutaciones vivas\n\nNinguna.\n";
    let primera =
        papeles::anotar_papel(estado, "Codex 1", Papel::Ayudante, "2026-11-20 08:00:00").unwrap();
    assert_eq!(
        papeles::anotar_papel(&primera, "Codex 1", Papel::Ayudante, "2026-11-20 08:10:00"),
        None,
        "{primera}"
    );
    // Tampoco una línea de otro apartado que nombre un Jefe releva al Jefe.
    let jefe =
        papeles::anotar_papel(estado, "Claude 1", Papel::Jefe, "2026-11-20 08:00:00").unwrap();
    let con_nota = jefe.replace(
        "## Mutaciones vivas\n",
        "## Mutaciones vivas\n- Claude 2, 2026-11-20 08:05:00: Jefe de proyecto revisa M1.\n",
    );
    assert_eq!(
        papeles::anotar_papel(&con_nota, "Claude 1", Papel::Jefe, "2026-11-20 08:10:00"),
        None,
        "{con_nota}"
    );
}

#[test]
fn una_linea_posterior_del_propio_agente_deja_sin_vigor_la_de_gestor() {
    // El agente anota su papel a su manera después de la línea de Gestor: la suya es la más
    // reciente, así que volver a elegir el papel de Gestor se anota otra vez.
    let estado = "# Estado\n\n## Papeles\n\n## Reservas activas\n\nNinguna.\n";
    let gestor =
        papeles::anotar_papel(estado, "Codex 1", Papel::Ayudante, "2026-11-20 08:00:00").unwrap();
    let propia = gestor.replace(
        "## Reservas activas",
        "- Codex 1, 2026-11-20 08:05:00: Jefe de proyecto por orden del Director.\n\n## Reservas activas",
    );
    assert!(
        papeles::anotar_papel(&propia, "Codex 1", Papel::Ayudante, "2026-11-20 08:10:00").is_some()
    );
}

#[test]
fn el_papel_crea_su_apartado_si_falta() {
    let nuevo = papeles::anotar_papel(
        "# Estado\n",
        "Gemini 1",
        Papel::Ayudante,
        "2026-11-19 20:00:00",
    )
    .unwrap();
    let papeles_ =
        &nuevo[nuevo.find("## Papeles").unwrap()..nuevo.find("## Reservas activas").unwrap()];
    assert!(
        papeles_.contains("- Gemini 1, 2026-11-19 20:00:00: **ayudante**"),
        "{nuevo}"
    );
}

#[test]
fn el_papel_se_anota_en_disco() {
    let proyecto = CarpetaTemporal::new();
    Entorno::default().inicializar(proyecto.ruta(), None, None);
    assert!(
        papeles::anotar_en_disco(proyecto.ruta(), "Claude 3", Papel::Ayudante, momento_fijo())
            .unwrap()
    );
    assert!(proyecto
        .leer(ESTADO)
        .contains("- Claude 3, 2026-10-26 15:30:00: **ayudante**"));
    assert!(!papeles::anotar_en_disco(
        proyecto.ruta(),
        "Claude 3",
        Papel::Ayudante,
        momento_fijo()
    )
    .unwrap());
}

// ── Código que cita los archivos de reglas ─────────────────

#[test]
fn avisa_del_codigo_que_cita_los_archivos_de_reglas() {
    let proyecto = CarpetaTemporal::new();
    proyecto.escribir(
        "src/prueba.rs",
        "let t = std::fs::read_to_string(\"AGENTS.md\");\n",
    );
    proyecto.escribir("docs/guia.md", "Lee AGENTS.md.\n");
    proyecto.escribir("target/debug/generado.rs", "CLAUDE.md\n");
    proyecto.escribir(".oculta/x.py", "GEMINI.md\n");

    assert_eq!(
        citas_de_reglas::buscar(proyecto.ruta()).unwrap(),
        ["src/prueba.rs"]
    );
    let informe = Entorno::default().inicializar(proyecto.ruta(), None, None);
    assert!(
        informe.avisos().iter().any(|a| a.contains("src/prueba.rs")),
        "{:?}",
        informe.avisos()
    );
}

#[test]
fn sin_citas_no_hay_aviso() {
    let proyecto = CarpetaTemporal::new();
    proyecto.escribir("src/main.rs", "fn main() {}\n");
    assert!(citas_de_reglas::buscar(proyecto.ruta()).unwrap().is_empty());
}

// ── Legado sin bloque pendiente ───────────────────────────────────────────────────

/// Lo archivado se cita en el archivo propio sin marcas y no se borra en ninguna preparación.
#[test]
fn lo_archivado_se_cita_sin_bloque_y_no_se_borra() {
    let proyecto = CarpetaTemporal::new();
    proyecto.escribir(".gestor/memoria-compartida.md", "tarea antigua\n");
    let entorno = Entorno::default();

    entorno.inicializar(proyecto.ruta(), None, None);
    let propio = proyecto.leer(".gestor/instrucciones-del-proyecto.md");
    assert!(
        !propio.contains(&marcas::inicio(marcas::LEGADO)),
        "{propio}"
    );
    assert!(
        propio.contains("memoria-compartida.md, ahora en"),
        "{propio}"
    );
    assert!(proyecto.existe(".gestor/archivo/sistema-anterior/memoria-compartida.md"));

    let informe = entorno.inicializar(proyecto.ruta(), None, None);
    assert!(proyecto.existe(".gestor/archivo/sistema-anterior/memoria-compartida.md"));
    assert!(!hay_cambio(
        &informe,
        ".gestor/archivo/sistema-anterior",
        TipoDeCambio::Borrado
    ));
    assert_eq!(
        proyecto.leer(".gestor/instrucciones-del-proyecto.md"),
        propio
    );
}

/// Un bloque pendiente que dejó una versión anterior se resuelve al preparar: lo que era de la
/// aplicación (su encabezado y su aviso antiguos) se va, lo del proyecto y la lista de archivados
/// se quedan como texto normal, y las marcas desaparecen.
#[test]
fn un_bloque_pendiente_anterior_se_resuelve_al_preparar() {
    let proyecto = CarpetaTemporal::new();
    let bloque = format!(
        "Instrucciones propias.\n\n{}\n## Instrucciones anteriores pendientes de consolidar\n\n\
         Gestor Agentes reunió aquí el 2026-11-01 el texto que este proyecto tenía en sus archivos de instrucciones anteriores (CLAUDE.md, AGENTS.md y GEMINI.md) y que no era de Gestor Agentes, sin los párrafos que se repetían entre ellos.\n\n\
         Se compila siempre en la VM.\n\n\
         - .gestor/claude/canal.md, ahora en .gestor/archivo/sistema-anterior/claude/canal.md\n{}\n",
        marcas::inicio(marcas::LEGADO),
        marcas::fin(marcas::LEGADO)
    );
    proyecto.escribir(".gestor/instrucciones-del-proyecto.md", &bloque);

    let informe = Entorno::default().inicializar(proyecto.ruta(), None, None);
    let propio = proyecto.leer(".gestor/instrucciones-del-proyecto.md");
    assert!(!propio.contains("GESTOR:LEGADO"), "{propio}");
    assert!(!propio.contains("pendientes de consolidar"), "{propio}");
    assert!(!propio.contains("reunió aquí el 2026-11-01"), "{propio}");
    assert!(propio.starts_with("Instrucciones propias.\n\n"), "{propio}");
    assert!(propio.contains("Se compila siempre en la VM."), "{propio}");
    assert!(propio.contains(&plantillas::aviso_archivados()), "{propio}");
    assert!(propio.contains(
        "- .gestor/claude/canal.md, ahora en .gestor/archivo/sistema-anterior/claude/canal.md"
    ));
    assert!(hay_cambio(
        &informe,
        ".gestor/instrucciones-del-proyecto.md",
        TipoDeCambio::Actualizado
    ));

    // Con solo texto de la aplicación, el bloque desaparece entero.
    let vacio = CarpetaTemporal::new();
    vacio.escribir(
        ".gestor/instrucciones-del-proyecto.md",
        &format!(
            "Instrucciones propias.\n\n{}\n## Instrucciones anteriores pendientes de consolidar\n{}\n",
            marcas::inicio(marcas::LEGADO),
            marcas::fin(marcas::LEGADO)
        ),
    );
    Entorno::default().inicializar(vacio.ruta(), None, None);
    assert_eq!(
        vacio.leer(".gestor/instrucciones-del-proyecto.md"),
        "Instrucciones propias.\n"
    );
}

#[test]
fn no_borra_un_archivo_del_legado_que_no_anoto() {
    let proyecto = CarpetaTemporal::new();
    proyecto.escribir(
        ".gestor/instrucciones-del-proyecto.md",
        "Instrucciones propias.\n",
    );
    proyecto.escribir(
        ".gestor/archivo/sistema-anterior/viejo.md",
        "de otra versión\n",
    );

    Entorno::default().inicializar(proyecto.ruta(), None, None);
    assert!(proyecto.existe(".gestor/archivo/sistema-anterior/viejo.md"));
}
