//! Un lanzador .cmd de npm se abre como node con su guion, sin pasar por
//! cmd.exe, que reinterpreta `&`, `%` y `^` en los argumentos. Si el lanzador no se entiende, se
//! abre el .cmd como antes.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::field_reassign_with_default,
    missing_docs
)]

mod comun;

use std::path::PathBuf;

use comun::{guion_powershell, peticion, plan, EntornoDeEnsayo};
use lanzador::npm::{self, DestinoDelLanzador};
use lanzador::{Herramienta, Sistema};

/// Lanzador como lo escribe cmd-shim para un guion con `#!/usr/bin/env node`
/// (https://github.com/npm/cmd-shim/blob/main/lib/index.js), con CRLF.
const LANZADOR: &str = "@ECHO off\r\nGOTO start\r\n:find_dp0\r\nSET dp0=%~dp0\r\nEXIT /b\r\n\
:start\r\nSETLOCAL\r\nCALL :find_dp0\r\n\r\nIF EXIST \"%dp0%\\node.exe\" (\r\n  \
SET \"_prog=%dp0%\\node.exe\"\r\n) ELSE (\r\n  SET \"_prog=node\"\r\n  \
SET PATHEXT=%PATHEXT:;.JS;=;%\r\n)\r\n\r\n\
endLocal & goto #_undefined_# 2>NUL || title %COMSPEC% & \
\"%_prog%\"  \"%dp0%\\node_modules\\@openai\\codex\\bin\\codex.js\" %*\r\n";

const NPM: &str = r"C:\npm";
const GUION: &str = r"C:\npm\node_modules\@openai\codex\bin\codex.js";
/// node.exe del PATH, como lo compone la búsqueda del doble (carpeta del PATH y nombre).
fn node_del_path() -> String {
    PathBuf::from(r"C:\node")
        .join("node.exe")
        .display()
        .to_string()
}

#[test]
fn lee_el_programa_y_el_guion_del_lanzador() {
    assert_eq!(
        npm::destino_del_lanzador(LANZADOR),
        Some(DestinoDelLanzador {
            programa: "node".to_owned(),
            guion: r"node_modules\@openai\codex\bin\codex.js".to_owned(),
        })
    );
    // Con argumentos propios entre el programa y el guion, o sin %*, no se entiende.
    let con_argumentos = LANZADOR.replace("\"%_prog%\"  ", "\"%_prog%\" --flag ");
    assert_eq!(npm::destino_del_lanzador(&con_argumentos), None);
    assert_eq!(
        npm::destino_del_lanzador(&LANZADOR.replace(" %*", "")),
        None
    );
    assert_eq!(npm::destino_del_lanzador("@ECHO off\r\n"), None);
}

fn entorno_con_lanzador(nombre: &str) -> EntornoDeEnsayo {
    EntornoDeEnsayo::default()
        .con_path(NPM)
        .con_path(r"C:\node")
        .con_texto(PathBuf::from(NPM).join(nombre), LANZADOR)
        .con_archivo(GUION)
        .con_archivo(node_del_path())
}

#[test]
fn codex_de_npm_se_abre_con_node_y_sin_cmd() {
    let mut p = peticion(Herramienta::Codex);
    p.carpeta_proyecto = PathBuf::from(r"C:\proyectos\A & B %X%");
    let entorno = entorno_con_lanzador("codex.cmd");
    let guion = guion_powershell(&plan(&p, Sistema::Windows, &entorno));
    assert!(
        guion.contains(&format!("& '{}' '{GUION}' '-c'", node_del_path())),
        "{guion}"
    );
    assert!(!guion.contains("codex.cmd"), "{guion}");
}

#[test]
fn claude_de_npm_prefiere_el_node_junto_al_lanzador() {
    let p = peticion(Herramienta::Claude);
    let junto = r"C:\npm\node.exe";
    let mut entorno = entorno_con_lanzador("claude.cmd").con_archivo(junto);
    entorno.personal = Some(PathBuf::from(r"C:\Users\usuario"));
    // El node del PATH va delante de la carpeta de npm: así el del PATH y el de junto al lanzador
    // son distintos en cualquier sistema y la prueba distingue cuál se elige.
    entorno.path.reverse();
    let guion = guion_powershell(&plan(&p, Sistema::Windows, &entorno));
    assert!(guion.contains(&format!("& '{junto}' '{GUION}'")), "{guion}");
}

#[test]
fn sin_guion_o_sin_node_se_abre_el_lanzador_como_antes() {
    let p = peticion(Herramienta::Codex);
    let cmd = PathBuf::from(NPM).join("codex.cmd");

    let mut sin_guion = entorno_con_lanzador("codex.cmd");
    sin_guion.archivos.remove(&PathBuf::from(GUION));
    let mut sin_node = entorno_con_lanzador("codex.cmd");
    sin_node.archivos.remove(&PathBuf::from(node_del_path()));
    let mut ilegible = entorno_con_lanzador("codex.cmd");
    ilegible.textos.clear();

    for entorno in [sin_guion, sin_node, ilegible] {
        let guion = guion_powershell(&plan(&p, Sistema::Windows, &entorno));
        assert!(guion.contains(&format!("& '{}'", cmd.display())), "{guion}");
    }
}
