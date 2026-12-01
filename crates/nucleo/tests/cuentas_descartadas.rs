//! Barreras de quitar un agente de la lista. La cuenta quitada se descarta, la
//! búsqueda no la vuelve a añadir, el descarte se guarda en datos/ y darla de alta a mano la
//! recupera. Cada prueba crea las cuentas en una carpeta personal temporal.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, missing_docs)]

mod comun;

use std::ffi::OsString;
use std::path::Path;

use comun::CarpetaTemporal;
use nucleo::configuracion::{Configuracion, HerramientaDelPerfil, PerfilDeAgente};
use nucleo::cuentas::{self, CuentaDescartada};
use nucleo::cuentas_de_agentes;

fn sin_variables(_: &str) -> Option<OsString> {
    None
}

/// Busca como Gestor: cuentas del equipo menos las descartadas, y pone los perfiles al día.
/// Devuelve cuántos perfiles ha añadido.
fn buscar(
    perfiles: &mut Vec<PerfilDeAgente>,
    descartadas: &[CuentaDescartada],
    personal: &Path,
) -> usize {
    let manuales = cuentas::manuales_de(perfiles, personal);
    let encontradas =
        cuentas_de_agentes::cuentas_del_equipo(personal, sin_variables, &manuales).cuentas;
    cuentas::incorporar_cuentas(
        perfiles,
        &cuentas::sin_descartadas(&encontradas, descartadas),
        personal,
    )
    .anadidos
}

fn claude(personal: &CarpetaTemporal, carpeta: &str) {
    personal.escribir(&format!("{carpeta}/.credentials.json"), "{}");
}

fn nombres(perfiles: &[PerfilDeAgente]) -> Vec<String> {
    perfiles.iter().map(PerfilDeAgente::nombre).collect()
}

/// Perfiles de dos cuentas de Claude, la por defecto y la copia «.claude-copia».
fn con_copia(personal: &CarpetaTemporal) -> Vec<PerfilDeAgente> {
    claude(personal, ".claude");
    claude(personal, ".claude-copia");
    let mut perfiles = Vec::new();
    assert_eq!(buscar(&mut perfiles, &[], personal.ruta()), 2);
    assert_eq!(nombres(&perfiles), ["Claude 1", "Claude 2"]);
    perfiles
}

#[test]
fn quitar_un_agente_lo_saca_de_la_lista_y_descarta_su_cuenta() {
    let personal = CarpetaTemporal::new();
    let mut perfiles = con_copia(&personal);

    let descartada = cuentas::quitar_perfil(&mut perfiles, "Claude 2", personal.ruta())
        .expect("existe")
        .expect("tiene cuenta");

    assert_eq!(nombres(&perfiles), ["Claude 1"]);
    assert_eq!(descartada.tipo, HerramientaDelPerfil::Claude);
    assert_eq!(
        descartada.carpeta.file_name().unwrap().to_str(),
        Some(".claude-copia")
    );
}

#[test]
fn la_busqueda_no_vuelve_a_anadir_una_cuenta_descartada() {
    let personal = CarpetaTemporal::new();
    let mut perfiles = con_copia(&personal);
    let mut descartadas = Vec::new();
    let descartada = cuentas::quitar_perfil(&mut perfiles, "Claude 2", personal.ruta())
        .unwrap()
        .unwrap();
    assert!(cuentas::descartar(&mut descartadas, descartada));

    assert_eq!(buscar(&mut perfiles, &descartadas, personal.ruta()), 0);
    assert_eq!(nombres(&perfiles), ["Claude 1"]);
    // Sin el descarte, la misma búsqueda la añadiría otra vez.
    assert_eq!(buscar(&mut perfiles, &[], personal.ruta()), 1);
}

#[test]
fn descartar_dos_veces_la_misma_cuenta_la_guarda_una_sola_vez() {
    let personal = CarpetaTemporal::new();
    let carpeta = personal.crear_carpeta(".claude-copia");
    let mut descartadas = Vec::new();
    let nueva = CuentaDescartada {
        tipo: HerramientaDelPerfil::Claude,
        carpeta: carpeta.clone(),
    };
    assert!(cuentas::descartar(&mut descartadas, nueva.clone()));
    assert!(!cuentas::descartar(&mut descartadas, nueva));
    assert_eq!(descartadas.len(), 1);
    // La misma carpeta de otra herramienta es otra cuenta.
    assert!(cuentas::descartar(
        &mut descartadas,
        CuentaDescartada {
            tipo: HerramientaDelPerfil::Codex,
            carpeta,
        }
    ));
    assert_eq!(descartadas.len(), 2);
}

#[test]
fn descartar_la_cuenta_de_una_herramienta_no_oculta_la_de_otra_en_la_misma_carpeta() {
    let personal = CarpetaTemporal::new();
    let carpeta = personal.crear_carpeta("cuentas-compartidas");
    let de_claude = cuentas::Cuenta {
        herramienta: cuentas::Herramienta::ClaudeCode,
        carpeta: carpeta.clone(),
        origen: cuentas::OrigenDeLaCuenta::Manual,
    };
    let solo_codex = [CuentaDescartada {
        tipo: HerramientaDelPerfil::Codex,
        carpeta: carpeta.clone(),
    }];
    assert_eq!(
        cuentas::sin_descartadas(std::slice::from_ref(&de_claude), &solo_codex),
        std::slice::from_ref(&de_claude)
    );
    let tambien_claude = [CuentaDescartada {
        tipo: HerramientaDelPerfil::Claude,
        carpeta,
    }];
    assert!(cuentas::sin_descartadas(&[de_claude], &tambien_claude).is_empty());
}

#[test]
fn dar_de_alta_a_mano_una_cuenta_descartada_la_readmite() {
    let personal = CarpetaTemporal::new();
    let mut perfiles = con_copia(&personal);
    let mut descartadas = Vec::new();
    let descartada = cuentas::quitar_perfil(&mut perfiles, "Claude 2", personal.ruta())
        .unwrap()
        .unwrap();
    let carpeta = descartada.carpeta.clone();
    cuentas::descartar(&mut descartadas, descartada);
    // Mientras no tiene perfil, la poda no la toca.
    assert!(!cuentas::podar_descartadas(
        &mut descartadas,
        &perfiles,
        personal.ruta()
    ));
    assert_eq!(descartadas.len(), 1);

    // El alta a mano se valida contra las cuentas encontradas sin las descartadas, como hace
    // Gestor, y la acepta.
    let manuales = cuentas::manuales_de(&perfiles, personal.ruta());
    let encontradas =
        cuentas_de_agentes::cuentas_del_equipo(personal.ruta(), sin_variables, &manuales).cuentas;
    let nombre = cuentas::dar_de_alta(
        &mut perfiles,
        HerramientaDelPerfil::Claude,
        &carpeta,
        personal.ruta(),
        &cuentas::sin_descartadas(&encontradas, &descartadas),
    )
    .unwrap();
    assert_eq!(nombre, "Claude 2");

    assert!(cuentas::podar_descartadas(
        &mut descartadas,
        &perfiles,
        personal.ruta()
    ));
    assert!(descartadas.is_empty());
    assert_eq!(buscar(&mut perfiles, &descartadas, personal.ruta()), 0);
    assert_eq!(nombres(&perfiles), ["Claude 1", "Claude 2"]);
}

#[test]
fn quitar_un_agente_sin_cuentas_no_descarta_nada_y_uno_inexistente_no_cambia_nada() {
    let personal = CarpetaTemporal::new();
    let mut perfiles = vec![
        PerfilDeAgente::new(HerramientaDelPerfil::Gemini, 1),
        PerfilDeAgente::new(HerramientaDelPerfil::Claude, 1),
    ];

    assert_eq!(
        cuentas::quitar_perfil(&mut perfiles, "Gemini 1", personal.ruta()),
        Some(None)
    );
    assert_eq!(nombres(&perfiles), ["Claude 1"]);
    assert_eq!(
        cuentas::quitar_perfil(&mut perfiles, "Codex 7", personal.ruta()),
        None
    );
    assert_eq!(nombres(&perfiles), ["Claude 1"]);
}

#[test]
fn las_cuentas_descartadas_se_guardan_en_datos_y_se_leen_igual() {
    let datos = CarpetaTemporal::new();
    let configuracion = Configuracion::new(datos.ruta());
    assert!(configuracion
        .cargar_cuentas_descartadas()
        .unwrap()
        .is_empty());

    let descartadas = vec![CuentaDescartada {
        tipo: HerramientaDelPerfil::Codex,
        carpeta: datos.ruta().join(".codex-copia"),
    }];
    configuracion
        .guardar_cuentas_descartadas(&descartadas)
        .unwrap();

    assert!(datos.existe("cuentas-descartadas.json"));
    assert_eq!(
        configuracion.cargar_cuentas_descartadas().unwrap(),
        descartadas
    );
}
