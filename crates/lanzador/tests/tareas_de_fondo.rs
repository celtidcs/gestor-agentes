//! Barreras de la protección de las tareas de fondo de Claude Code: la consola de Claude Code se
//! abre con CLAUDE_CODE_DISABLE_BG_SHELL_PRESSURE_REAP=1 cuando la petición lo pide, en Windows y
//! en Linux, y ninguna otra herramienta la recibe aunque la petición lo pida.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, missing_docs)]

mod comun;

use std::path::PathBuf;

use comun::{guion_bash, guion_powershell, peticion, plan, EntornoDeEnsayo};
use lanzador::{Herramienta, PlanDeLanzamiento, Sistema};

const VARIABLE: &str = "CLAUDE_CODE_DISABLE_BG_SHELL_PRESSURE_REAP";

/// El guion que abre la terminal en ese sistema.
fn guion(plan: &PlanDeLanzamiento, sistema: Sistema) -> String {
    match sistema {
        Sistema::Windows => guion_powershell(plan),
        Sistema::Linux => guion_bash(plan),
    }
}

/// Ejecutable fijado que existe en el entorno de ensayo.
fn ejecutable(herramienta: Herramienta) -> PathBuf {
    PathBuf::from("/bin").join(format!("{herramienta:?}").to_lowercase())
}

#[test]
fn claude_code_se_abre_con_las_tareas_de_fondo_protegidas_si_se_pide() {
    let programa = ejecutable(Herramienta::Claude);
    let entorno = EntornoDeEnsayo::default().con_archivo(programa.clone());
    let mut p = peticion(Herramienta::Claude);
    p.ejecutable = Some(programa);
    p.proteger_tareas_de_fondo = true;

    let windows = guion(&plan(&p, Sistema::Windows, &entorno), Sistema::Windows);
    let linux = guion(&plan(&p, Sistema::Linux, &entorno), Sistema::Linux);

    assert!(
        windows.contains(&format!("$env:{VARIABLE} = '1'")),
        "{windows}"
    );
    assert!(linux.contains(&format!("export {VARIABLE}='1'")), "{linux}");
    // La variable va en el entorno del proceso, antes de abrir Claude Code. La ruta se toma del
    // plan, porque en Windows PathBuf la une con «\».
    let ruta = ejecutable(Herramienta::Claude)
        .to_string_lossy()
        .into_owned();
    for guion in [&windows, &linux] {
        let variable = guion.find(VARIABLE).expect("falta la variable");
        let programa = guion.find(ruta.as_str()).expect("falta el programa");
        assert!(variable < programa, "{guion}");
    }
}

#[test]
fn claude_code_sin_la_proteccion_no_recibe_la_variable() {
    let programa = ejecutable(Herramienta::Claude);
    let entorno = EntornoDeEnsayo::default().con_archivo(programa.clone());
    let mut p = peticion(Herramienta::Claude);
    p.ejecutable = Some(programa);
    p.proteger_tareas_de_fondo = false;
    for sistema in [Sistema::Windows, Sistema::Linux] {
        let texto = guion(&plan(&p, sistema, &entorno), sistema);
        assert!(!texto.contains(VARIABLE), "{sistema:?}: {texto}");
    }
}

#[test]
fn ninguna_otra_herramienta_recibe_la_variable_aunque_se_pida() {
    for herramienta in [
        Herramienta::Codex,
        Herramienta::Gemini,
        Herramienta::Programator,
    ] {
        let programa = ejecutable(herramienta);
        let mut entorno = EntornoDeEnsayo::default().con_archivo(programa.clone());
        entorno.datos_locales = Some(PathBuf::from("/datos"));
        let mut p = peticion(herramienta);
        p.ejecutable = Some(programa);
        p.proteger_tareas_de_fondo = true;
        for sistema in [Sistema::Windows, Sistema::Linux] {
            let completo = format!("{:?}", plan(&p, sistema, &entorno));
            assert!(
                !completo.contains(VARIABLE),
                "{herramienta:?} en {sistema:?}: {completo}"
            );
        }
    }
}
