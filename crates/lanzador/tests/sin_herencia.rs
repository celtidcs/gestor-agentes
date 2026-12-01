//! Con la salida redirigida, la terminal se abre con Start-Process desde un
//! PowerShell intermedio, para que no herede los manejadores del padre.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::field_reassign_with_default,
    missing_docs
)]

mod comun;

use std::ffi::OsString;
use std::path::PathBuf;

use comun::{con_su_ejecutable, decodificar_base64, peticion, plan, textos};
use lanzador::{sin_herencia, Herramienta, Sistema};

fn orden_del_intermedio(argumentos: &[OsString]) -> String {
    let textos = textos(argumentos);
    assert_eq!(
        textos[..4],
        [
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass"
        ]
    );
    assert_eq!(textos[4], "-EncodedCommand");
    assert_eq!(textos.len(), 6);
    let bytes = decodificar_base64(&textos[5]);
    let unidades: Vec<u16> = bytes
        .chunks(2)
        .map(|par| u16::from_le_bytes([par[0], par[1]]))
        .collect();
    String::from_utf16(&unidades).unwrap()
}

#[test]
fn la_terminal_de_claude_se_abre_con_start_process() {
    let mut p = peticion(Herramienta::Claude);
    p.carpeta_proyecto = PathBuf::from(r"C:\proyectos\O'Brien");
    p.ejecutable = Some(PathBuf::from(r"C:\herramientas\claude.exe"));
    let entorno = con_su_ejecutable(&p);
    let original = plan(&p, Sistema::Windows, &entorno);

    let intermedio = sin_herencia::por_start_process(&original).unwrap();
    assert_eq!(intermedio.programa, PathBuf::from("powershell.exe"));
    assert_eq!(intermedio.variables, original.variables);
    assert_eq!(intermedio.carpeta, original.carpeta);
    let argumentos = textos(&original.argumentos);
    assert_eq!(
        orden_del_intermedio(&intermedio.argumentos),
        format!(
            "Start-Process -FilePath 'powershell.exe' -WorkingDirectory 'C:\\proyectos\\O''Brien' \
             -ArgumentList '{}','{}','{}'",
            argumentos[0], argumentos[1], argumentos[2]
        )
    );
}

#[test]
fn un_argumento_con_espacios_no_se_cambia() {
    let mut p = peticion(Herramienta::Claude);
    p.ejecutable = Some(PathBuf::from(r"C:\herramientas\claude.exe"));
    let mut original = plan(&p, Sistema::Windows, &con_su_ejecutable(&p));
    original.argumentos.push(OsString::from("con espacio"));
    assert_eq!(sin_herencia::por_start_process(&original), None);
    original.argumentos.pop();
    original.argumentos.push(OsString::new());
    assert_eq!(sin_herencia::por_start_process(&original), None);
}
