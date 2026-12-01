//! Vigilantes de una versión anterior que siguen en marcha en un proyecto.
//!
//! Una sesión de agente que se abrió con otra versión de Gestor Agentes sigue lanzando el
//! vigilante de entonces: los guiones vigilar-canal.ps1 y vigilar-canal.sh hasta la 3.5.1, o el
//! gestor-vigilante que había en .gestor/vigilante/ antes de que la versión nueva lo cambiara
//! (la copia en uso se aparta con otro nombre, ver [`super::vigilante`]). Esos vigilantes no
//! avisan bien y se acumulan. Aquí se decide cuáles son, a partir de los procesos ya leídos: es
//! lógica pura, sin el sistema ni el disco.
//!
//! Un proceso es un vigilante anterior del proyecto si:
//! - es un intérprete cuya línea de órdenes cita un guion de [`super::vigilante::GUIONES_ANTERIORES`]
//!   y trabaja en la carpeta del proyecto, porque los agentes lo lanzaban con la ruta relativa; o
//! - su ejecutable es un gestor-vigilante de la carpeta del vigilante del proyecto y arrancó antes
//!   de que se escribiera la copia actual, así que ejecuta la de antes.

use std::path::{Path, PathBuf};

use canal::rutas::{self, Mayusculas};

use super::vigilante::{CARPETA_DEL_VIGILANTE, GUIONES_ANTERIORES, NOMBRE_DEL_VIGILANTE};

/// Lo que se sabe de un proceso en marcha.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcesoEnMarcha {
    /// Identificador del proceso.
    pub pid: u32,
    /// Segundos desde 1970 en que arrancó. Con el pid, identifica el proceso aunque el sistema
    /// reutilice el número.
    pub arranque: u64,
    /// Ejecutable, si el sistema lo da.
    pub ejecutable: Option<PathBuf>,
    /// Carpeta de trabajo, si el sistema la da.
    pub carpeta: Option<PathBuf>,
    /// Línea de órdenes, argumento a argumento.
    pub argumentos: Vec<String>,
}

/// Por qué un proceso es un vigilante anterior.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Anterioridad {
    /// Es uno de los guiones de antes de la 3.6.0.
    Guion,
    /// Es un gestor-vigilante que arrancó antes de la copia actual.
    CopiaAnterior,
}

/// Los vigilantes anteriores del proyecto de `raiz` entre los `procesos`, con el motivo.
/// `copia_actual` es el momento, en segundos desde 1970, en que se escribió el gestor-vigilante
/// que hay ahora en el proyecto; si no se sabe, no se marca ningún gestor-vigilante, porque no
/// hay con qué comparar.
#[must_use]
pub fn anteriores<'a>(
    procesos: &'a [ProcesoEnMarcha],
    raiz: &Path,
    copia_actual: Option<u64>,
) -> Vec<(&'a ProcesoEnMarcha, Anterioridad)> {
    procesos
        .iter()
        .filter_map(|proceso| {
            if es_guion_anterior(proceso, raiz) {
                return Some((proceso, Anterioridad::Guion));
            }
            let copia = copia_actual?;
            (es_vigilante_del_proyecto(proceso, raiz) && proceso.arranque < copia)
                .then_some((proceso, Anterioridad::CopiaAnterior))
        })
        .collect()
}

/// Si el proceso cita un guion anterior del vigilante y trabaja en la carpeta del proyecto.
fn es_guion_anterior(proceso: &ProcesoEnMarcha, raiz: &Path) -> bool {
    let cita_un_guion = proceso.argumentos.iter().any(|argumento| {
        let argumento = comparable(argumento);
        GUIONES_ANTERIORES
            .iter()
            .any(|guion| argumento.ends_with(&comparable(guion)))
    });
    cita_un_guion
        && proceso
            .carpeta
            .as_deref()
            .is_some_and(|carpeta| misma_ruta(carpeta, raiz))
}

/// Si el ejecutable del proceso es un gestor-vigilante de la carpeta del vigilante del proyecto,
/// con cualquier sufijo: el de la copia apartada o el que pone Linux a un archivo borrado.
fn es_vigilante_del_proyecto(proceso: &ProcesoEnMarcha, raiz: &Path) -> bool {
    let Some(ejecutable) = proceso.ejecutable.as_deref() else {
        return false;
    };
    let carpeta = raiz.join(CARPETA_DEL_VIGILANTE);
    let en_la_carpeta = ejecutable
        .parent()
        .is_some_and(|padre| misma_ruta(padre, &carpeta));
    let es_el_vigilante = ejecutable
        .file_name()
        .and_then(|nombre| nombre.to_str())
        .is_some_and(|nombre| nombre.starts_with(NOMBRE_DEL_VIGILANTE));
    en_la_carpeta && es_el_vigilante
}

/// Si dos rutas son la misma, sin distinguir el tipo de barra ni la barra final, y en Windows sin
/// distinguir mayúsculas.
fn misma_ruta(una: &Path, otra: &Path) -> bool {
    comparable(&una.to_string_lossy()) == comparable(&otra.to_string_lossy())
}

/// Forma de una ruta para compararla (ver [`misma_ruta`]).
fn comparable(ruta: &str) -> String {
    let mayusculas = if cfg!(windows) {
        Mayusculas::NoCuentan
    } else {
        Mayusculas::Cuentan
    };
    rutas::forma_comparable(ruta, mayusculas)
}
