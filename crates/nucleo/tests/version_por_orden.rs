//! Barreras de la versión de Programator cuando su ejecutable no lleva recurso de
//! versión (Linux), preguntándosela con --version. La respuesta real de Programator 1.4.0 es
//! «Programator 1.4.0» y un salto de línea, con código 0.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, missing_docs)]

use std::cell::RefCell;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use nucleo::actualizaciones::Version;
use nucleo::git::{EjecutorDeProcesos, ProgramaNoDisponible, ResultadoDeProceso};
use nucleo::version_de_programa::{version_en_respuesta, version_por_orden, OPCION_DE_VERSION};

fn version(texto: &str) -> Option<Version> {
    Version::desde_etiqueta(texto)
}

/// Ejecutor que anota cada orden y responde siempre lo mismo.
struct EjecutorFalso {
    respuesta: Result<(i32, &'static str), ()>,
    ordenes: RefCell<Vec<(String, Vec<OsString>, PathBuf)>>,
}

impl EjecutorFalso {
    fn que_responde(codigo: i32, salida: &'static str) -> Self {
        Self {
            respuesta: Ok((codigo, salida)),
            ordenes: RefCell::new(Vec::new()),
        }
    }

    fn que_no_termina() -> Self {
        Self {
            respuesta: Err(()),
            ordenes: RefCell::new(Vec::new()),
        }
    }
}

impl EjecutorDeProcesos for EjecutorFalso {
    fn ejecutar(
        &self,
        programa: &str,
        argumentos: &[OsString],
        carpeta: &Path,
    ) -> Result<ResultadoDeProceso, ProgramaNoDisponible> {
        self.ordenes.borrow_mut().push((
            programa.to_owned(),
            argumentos.to_vec(),
            carpeta.to_path_buf(),
        ));
        match self.respuesta {
            Ok((codigo_de_salida, salida)) => Ok(ResultadoDeProceso {
                codigo_de_salida,
                salida: salida.to_owned(),
                error: String::new(),
            }),
            Err(()) => Err(ProgramaNoDisponible::SinRespuesta {
                programa: programa.to_owned(),
                segundos: 1,
            }),
        }
    }
}

#[test]
fn lee_la_version_de_la_respuesta_real_de_programator() {
    assert_eq!(
        version_en_respuesta("Programator 1.4.0\n"),
        version("1.4.0")
    );
    assert_eq!(
        version_en_respuesta("\r\n  Programator 0.12.3  \r\n"),
        version("0.12.3")
    );
}

#[test]
fn una_respuesta_sin_la_linea_de_version_no_da_version() {
    for salida in [
        "",
        "No entiendo «--version». Prueba «programator --ayuda».\n",
        "Programator\n",
        "Programator 1.4\n",
        "Programator 1.4.0-rc1\n",
        "Otro 1.4.0\n",
        "programator 1.4.0\n",
    ] {
        assert_eq!(version_en_respuesta(salida), None, "{salida:?}");
    }
}

#[test]
fn pregunta_con_la_opcion_de_version_desde_la_carpeta_del_ejecutable() {
    let ejecutor = EjecutorFalso::que_responde(0, "Programator 1.4.0\n");
    let ejecutable = Path::new("/opt/programator-1.4.0/programator");

    assert_eq!(version_por_orden(&ejecutor, ejecutable), version("1.4.0"));
    let ordenes = ejecutor.ordenes.borrow();
    assert_eq!(ordenes.len(), 1);
    assert_eq!(ordenes[0].0, ejecutable.to_str().unwrap());
    assert_eq!(ordenes[0].1, [OsString::from(OPCION_DE_VERSION)]);
    assert_eq!(ordenes[0].2, Path::new("/opt/programator-1.4.0"));
    assert_eq!(OPCION_DE_VERSION, "--version");
}

#[test]
fn un_ejecutable_sin_carpeta_se_pregunta_desde_la_carpeta_actual() {
    let ejecutor = EjecutorFalso::que_responde(0, "Programator 1.4.0\n");
    assert_eq!(
        version_por_orden(&ejecutor, Path::new("programator")),
        version("1.4.0")
    );
    assert_eq!(ejecutor.ordenes.borrow()[0].2, Path::new("."));
}

#[test]
fn un_codigo_de_error_o_un_programa_que_no_responde_no_dan_version() {
    let con_error = EjecutorFalso::que_responde(2, "Programator 1.4.0\n");
    assert_eq!(
        version_por_orden(&con_error, Path::new("/opt/p/programator")),
        None
    );
    let sin_respuesta = EjecutorFalso::que_no_termina();
    assert_eq!(
        version_por_orden(&sin_respuesta, Path::new("/opt/p/programator")),
        None
    );
}
