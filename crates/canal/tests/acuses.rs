//! Un encargo ya acusado en la bandeja del agente no vuelve a avisarse.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, missing_docs)]

use canal::acuses;
use canal::encargos;
use canal::identidad::Identidad;

/// Bandeja de Codex 1 con el acuse de un encargo.
const BANDEJA_DE_CODEX: &str = "# Bandeja de Codex 1\n\n\
    LATIDO: 2026-11-22 13:27:10\n\n\
    PRUEBA-1 recibido 13:27:10\n";

#[test]
fn la_etiqueta_es_la_primera_palabra_en_mayusculas_tras_los_destinatarios() {
    assert_eq!(
        acuses::etiqueta("Para Codex 1: PRUEBA-1").as_deref(),
        Some("PRUEBA-1")
    );
    assert_eq!(
        acuses::etiqueta("Para Gemini 1. Petición REVISION-36D: revisa el punto 7").as_deref(),
        Some("REVISION-36D")
    );
    assert_eq!(
        acuses::etiqueta("Para Codex 1: CASO-6").as_deref(),
        Some("CASO-6")
    );
    assert_eq!(acuses::etiqueta("Para Codex 1: revisa esto"), None);
    assert_eq!(acuses::etiqueta("Para Codex 1: T4"), None);
}

#[test]
fn el_acuse_vale_en_cualquier_forma_y_despues_del_latido_del_encargo() {
    assert!(acuses::acusado(
        "PRUEBA-1",
        Some("2026-11-22 13:17:48"),
        BANDEJA_DE_CODEX
    ));
    let mayusculas = "LATIDO: 2026-11-22 14:50:26\n\nRECIBIDO 14:50:22: CASO-6 recibido.\n";
    assert!(acuses::acusado(
        "CASO-6",
        Some("2026-11-22 14:48:25"),
        mayusculas
    ));
}

#[test]
fn un_acuse_anterior_al_encargo_u_otra_etiqueta_no_valen() {
    assert!(!acuses::acusado(
        "PRUEBA-1",
        Some("2026-11-22 13:30:00"),
        BANDEJA_DE_CODEX
    ));
    assert!(!acuses::acusado(
        "PING-2",
        Some("2026-11-22 13:17:48"),
        BANDEJA_DE_CODEX
    ));
    let sin_palabra = "LATIDO: 2026-11-22 14:00:00\n\nPRUEBA-1 lo miro luego\n";
    assert!(!acuses::acusado(
        "PRUEBA-1",
        Some("2026-11-22 13:17:48"),
        sin_palabra
    ));
}

#[test]
fn cada_encargo_lleva_el_latido_de_su_intervencion() {
    let yo = Identidad::leer("Codex 1").unwrap();
    let bandeja = "LATIDO: 2026-11-22 13:17:48\n\nPara Codex 1: PRUEBA-1\n- Responde.\n";
    let leidos = encargos::encargos_para(bandeja, &yo);
    assert_eq!(leidos.len(), 1);
    assert_eq!(leidos[0].latido.as_deref(), Some("2026-11-22 13:17:48"));
}

/// El cierre con «HECHO», con etiqueta o sin ella, y solo a tiempo.
#[test]
fn un_encargo_se_cierra_con_hecho_a_tiempo() {
    let propia = "LATIDO: 2026-11-30 23:30:00

HECHO 23:30:00: TAREA-31-P5, en verde.

                  LATIDO: 2026-11-30 23:40:00

hecho 23:40:00: guía revisada.
";
    assert!(acuses::cerrado(
        Some("TAREA-31-P5"),
        Some("2026-11-30 22:45:59"),
        propia
    ));
    assert!(!acuses::cerrado(
        Some("TAREA-31-D14"),
        Some("2026-11-30 22:45:59"),
        propia
    ));
    assert!(!acuses::cerrado(
        Some("TAREA-31-P5"),
        Some("2026-11-30 23:35:00"),
        propia
    ));
    assert!(acuses::cerrado(None, Some("2026-11-30 23:35:00"), propia));
    assert!(!acuses::cerrado(None, Some("2026-11-30 23:45:00"), propia));
    // Un HECHO con la etiqueta de otro encargo no cierra uno sin etiqueta.
    let solo_con_etiqueta = "LATIDO: 2026-11-30 23:30:00

HECHO 23:30:00: TAREA-31-P5.
";
    assert!(!acuses::cerrado(
        None,
        Some("2026-11-30 23:00:00"),
        solo_con_etiqueta
    ));
    // Un RECIBIDO no es un cierre.
    let recibido = "LATIDO: 2026-11-30 23:30:00

RECIBIDO 23:30:00: TAREA-31-P5.
";
    assert!(!acuses::cerrado(Some("TAREA-31-P5"), None, recibido));
}
