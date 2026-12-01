//! Barreras del equipo según «## Papeles» : las tres formas de anotar un
//! papel, la fecha más reciente por encima del orden del archivo, el relevo del Jefe y los
//! apartados sin nadie.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, missing_docs)]

use canal::papeles::{equipo, Papel};

/// estado.md con ese cuerpo en el apartado de papeles.
fn estado(cuerpo: &str) -> String {
    format!("# Estado\n\n## Papeles\n\n{cuerpo}\n\n## Rama y versión\n\n- Claude 9, 2026-12-01 10:00: **Jefe de proyecto** fuera del apartado\n")
}

fn nombres(equipo: &canal::papeles::Equipo) -> (Option<String>, Vec<String>) {
    (
        equipo.jefe.as_ref().map(|j| j.identidad.clone()),
        equipo
            .ayudantes
            .iter()
            .map(|a| a.identidad.clone())
            .collect(),
    )
}

#[test]
fn la_forma_de_la_plantilla_da_el_jefe_y_los_ayudantes() {
    let texto = estado(
        "- Jefe de proyecto: Claude 2 (Director, 2026-11-16 13:56; anotado por Claude 2). Sustituye a Claude 1.\n\
         - Ayudantes: Gemini 1 (Director, 2026-11-13 12:22), Codex 1 (Director, 2026-11-13 12:22)",
    );
    let visto = equipo(&texto);
    assert_eq!(
        nombres(&visto),
        (
            Some("Claude 2".into()),
            vec!["Gemini 1".into(), "Codex 1".into()]
        )
    );
    assert_eq!(
        visto.jefe.unwrap().fecha.as_deref(),
        Some("2026-11-16 13:56:00")
    );
}

#[test]
fn la_forma_fechada_da_el_papel_de_cada_agente() {
    let texto = estado(
        "- Claude 2, 2026-11-22 09:21:23: **Jefe de proyecto** (elegido por el Director en Gestor Agentes al lanzarlo).\n\
         - Claude 1, 2026-11-23 12:26:52: **ayudante** (Director).",
    );
    let visto = equipo(&texto);
    assert_eq!(
        nombres(&visto),
        (Some("Claude 2".into()), vec!["Claude 1".into()])
    );
    assert_eq!(visto.ayudantes[0].papel, Papel::Ayudante);
    assert_eq!(
        visto.ayudantes[0].fecha.as_deref(),
        Some("2026-11-23 12:26:52")
    );
}

#[test]
fn las_formas_mezcladas_las_decide_la_fecha_mas_reciente_y_no_el_orden() {
    // Claude 1 aparece dos veces: la anotación de abajo es más antigua, así que vale la de arriba.
    let texto = estado(
        "- Jefe de proyecto: Claude 2 (Director, 2026-11-16 13:56)\n\
         - Claude 1, 2026-11-30 22:26:46: **ayudante** (elegido por el Director en Gestor Agentes al lanzarlo).\n\
         - Ayudantes: Gemini 1 (Director, 2026-11-13 12:22)\n\
         - Claude 1, 2026-11-20 08:00:00: **Jefe de proyecto** (Director).",
    );
    let visto = equipo(&texto);
    assert_eq!(
        nombres(&visto),
        (
            Some("Claude 2".into()),
            vec!["Claude 1".into(), "Gemini 1".into()]
        )
    );
}

#[test]
fn un_jefe_relevado_se_queda_sin_papel_y_vale_el_mas_reciente() {
    let texto = estado(
        "- Jefe de proyecto: Claude 1 (Director, 2026-11-13 12:22)\n\
         - Claude 2, 2026-11-16 13:56: **Jefe de proyecto** (Director).",
    );
    assert_eq!(nombres(&equipo(&texto)), (Some("Claude 2".into()), vec![]));
}

#[test]
fn un_jefe_que_pasa_a_ayudante_deja_de_ser_jefe() {
    let texto = estado(
        "- Claude 2, 2026-11-16 13:56: **Jefe de proyecto** (Director).\n\
         - Claude 2, 2026-11-17 10:00: **ayudante** (Director).",
    );
    assert_eq!(nombres(&equipo(&texto)), (None, vec!["Claude 2".into()]));
}

#[test]
fn sin_nadie_asignado_o_sin_apartado_el_equipo_esta_vacio() {
    let plantilla = estado("- Jefe de proyecto: sin asignar\n- Ayudantes: ninguno anotado");
    assert_eq!(nombres(&equipo(&plantilla)), (None, vec![]));
    assert_eq!(nombres(&equipo("# Estado\n\nNada.\n")), (None, vec![]));
}

#[test]
fn una_anotacion_sin_fecha_cuenta_como_la_mas_antigua() {
    let texto = estado(
        "- Claude 1, 2026-11-23 12:26:52: **ayudante** (Director).\n\
         - Jefe de proyecto: Claude 1",
    );
    assert_eq!(nombres(&equipo(&texto)), (None, vec!["Claude 1".into()]));
}
