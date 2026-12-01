//! --equipo: quién es el Jefe, quiénes son los ayudantes y si cada uno tiene la sesión abierta.
//!
//! El papel sale solo de «## Papeles» de estado.md ([`canal::papeles`]); nunca de otras notas. Que
//! un agente tenga papel no quiere decir que esté trabajando, así que se dice aparte en qué estado
//! está su sesión:
//! - vigilando: su vivo.json apunta a un vigilante vivo;
//! - sesión abierta sin vigilante: no vigila, pero el proceso de su herramienta, anotado en
//!   sesion.json, sigue vivo (un vigilante --hasta-cambio borra su vivo.json en cada aviso hasta
//!   que el agente lo rearma, y eso no cierra la sesión);
//! - sesión cerrada: el proceso anotado en sesion.json ya no está;
//! - sin rastro: no hay nada anotado; se da el último LATIDO de su bandeja para juzgarlo.
//!
//! De cada ayudante dice además el último encargo que le ha hecho el Jefe y, si tiene la sesión
//! abierta y ninguno, avisa de que hay que repartirle trabajo: un ayudante disponible que solo
//! espera la verificación final es un fallo del reparto.
//!
//! Lo que decide ([`estado_de_la_sesion`], [`lineas`], [`ultimo_encargo`]) no toca disco ni
//! procesos.

use std::fs;
use std::path::Path;

use canal::acuses;
use canal::contrato::{self, ARCHIVO_DE_SESION, ARCHIVO_VIVO};
use canal::encargos::{self, Encargo};
use canal::identidad::Identidad;
use canal::papeles::{self, Equipo, Papel, PapelAnotado};

use crate::opciones::ProcesoMarcado;
use crate::procesos::{self, Procesos};
use crate::recuerdo;
use crate::vivo;

/// En qué estado está la sesión de un agente.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstadoDeLaSesion {
    /// Tiene un vigilante vivo.
    Vigilando,
    /// No vigila, pero el proceso de su herramienta sigue vivo.
    AbiertaSinVigilante,
    /// El proceso anotado de su herramienta ya no está.
    Cerrada,
    /// No hay nada anotado.
    SinRastro,
}

impl EstadoDeLaSesion {
    /// Cómo se dice en la salida de --equipo.
    #[must_use]
    pub const fn texto(self) -> &'static str {
        match self {
            Self::Vigilando => "vigilando",
            Self::AbiertaSinVigilante => "sesión abierta sin vigilante",
            Self::Cerrada => "sesión cerrada",
            Self::SinRastro => "sin rastro de sesión",
        }
    }
}

/// Lo anotado de un agente en su carpeta: el vigilante de vivo.json y el proceso de sesion.json.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RastroDelAgente {
    /// Vigilante anotado en vivo.json.
    pub vigilante: Option<ProcesoMarcado>,
    /// Proceso de la herramienta anotado en sesion.json.
    pub sesion: Option<ProcesoMarcado>,
}

/// El estado de la sesión según lo anotado y `esta_vivo`, que dice si un proceso sigue en marcha.
#[must_use]
pub fn estado_de_la_sesion(
    rastro: RastroDelAgente,
    esta_vivo: &mut dyn FnMut(ProcesoMarcado) -> bool,
) -> EstadoDeLaSesion {
    if rastro.vigilante.is_some_and(&mut *esta_vivo) {
        return EstadoDeLaSesion::Vigilando;
    }
    match rastro.sesion {
        Some(sesion) if esta_vivo(sesion) => EstadoDeLaSesion::AbiertaSinVigilante,
        Some(_) => EstadoDeLaSesion::Cerrada,
        None => EstadoDeLaSesion::SinRastro,
    }
}

/// Lo que se sabe de un miembro del equipo para escribir su línea.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Miembro {
    /// Su anotación en «## Papeles».
    pub anotado: PapelAnotado,
    /// El estado de su sesión.
    pub sesion: EstadoDeLaSesion,
    /// Su último LATIDO, si su bandeja tiene alguno.
    pub ultimo_latido: Option<String>,
    /// Solo de un ayudante: el último encargo que le ha hecho el Jefe en su bandeja, con el LATIDO
    /// que lo precede («sin hora» si no lo hay); nada si no le ha hecho ninguno.
    pub encargo_del_jefe: Option<String>,
    /// Solo de un ayudante: cuántos encargos del Jefe de esta sesión no ha cerrado con «HECHO».
    pub encargos_abiertos: usize,
}

impl Miembro {
    /// Si tiene la sesión abierta, vigile o no.
    const fn en_sesion(&self) -> bool {
        matches!(
            self.sesion,
            EstadoDeLaSesion::Vigilando | EstadoDeLaSesion::AbiertaSinVigilante
        )
    }
}

/// Lo que se dice de un encargo del Jefe sin LATIDO delante.
const ENCARGO_SIN_HORA: &str = "sin hora";

/// Las líneas de la salida de --equipo: el Jefe, cada ayudante y, si no hay ninguno, qué hacer.
#[must_use]
pub fn lineas(jefe: Option<&Miembro>, ayudantes: &[Miembro]) -> Vec<String> {
    let mut lineas = vec![match jefe {
        Some(jefe) => linea_de(jefe),
        None => String::from(
            "EQUIPO: ningún Jefe de proyecto anotado en ## Papeles: el papel lo decide el Director",
        ),
    }];
    if ayudantes.is_empty() {
        lineas.push(String::from(
            "EQUIPO: ningún ayudante anotado en ## Papeles: pregunta al Director quién es",
        ));
    }
    for ayudante in ayudantes {
        lineas.push(linea_de(ayudante));
        if ayudante.en_sesion() && ayudante.encargos_abiertos == 0 {
            let motivo = if ayudante.encargo_del_jefe.is_none() {
                "ningún encargo del Jefe"
            } else {
                "todos sus encargos cerrados"
            };
            lineas.push(format!(
                "EQUIPO: aviso: {} tiene la sesión abierta y {motivo}: repártele trabajo",
                ayudante.anotado.identidad
            ));
        }
    }
    lineas
}

/// La línea de un miembro.
fn linea_de(miembro: &Miembro) -> String {
    let anotado = miembro
        .anotado
        .fecha
        .as_deref()
        .map(|fecha| format!(" (anotado {fecha})"))
        .unwrap_or_default();
    let latido = miembro.ultimo_latido.as_deref().map_or_else(
        || String::from("sin LATIDO"),
        |hora| format!("último LATIDO {hora}"),
    );
    let encargo = match (miembro.anotado.papel, miembro.encargo_del_jefe.as_deref()) {
        (Papel::Jefe, _) => String::new(),
        (Papel::Ayudante, Some(hora)) => format!(
            "; último encargo del Jefe {hora}; abiertos {}",
            miembro.encargos_abiertos
        ),
        (Papel::Ayudante, None) => String::from("; sin encargos del Jefe"),
    };
    format!(
        "EQUIPO: {}: {}{anotado}; {}; {latido}{encargo}",
        miembro.anotado.papel.nombre(),
        miembro.anotado.identidad,
        miembro.sesion.texto()
    )
}

/// El último encargo de la bandeja del Jefe para `ayudante`, con el LATIDO que lo precede.
#[must_use]
pub fn ultimo_encargo(bandeja_del_jefe: &str, ayudante: &Identidad) -> Option<String> {
    encargos::encargos_para(bandeja_del_jefe, ayudante)
        .pop()
        .map(|encargo| hora_del_encargo(&encargo))
}

/// El LATIDO que precede a un encargo, o «sin hora».
fn hora_del_encargo(encargo: &Encargo) -> String {
    encargo
        .latido
        .clone()
        .unwrap_or_else(|| ENCARGO_SIN_HORA.to_owned())
}

/// Lo que el Jefe le ha encargado a un ayudante en su sesión: la hora del último encargo y cuántos
/// no ha cerrado el ayudante en su `bandeja` (ver [`canal::acuses::cerrado`]).
#[must_use]
pub fn encargos_de_la_sesion(
    bandeja_del_jefe: &str,
    ayudante: &Identidad,
    anotado: Option<&str>,
    bandeja: &str,
) -> (Option<String>, usize) {
    let de_la_sesion: Vec<Encargo> = encargos::encargos_para(bandeja_del_jefe, ayudante)
        .into_iter()
        .filter(|encargo| es_de_esta_sesion(&hora_del_encargo(encargo), anotado))
        .collect();
    let abiertos = de_la_sesion
        .iter()
        .filter(|encargo| {
            let etiqueta = acuses::etiqueta(&encargo.primera_linea);
            !acuses::cerrado(etiqueta.as_deref(), encargo.latido.as_deref(), bandeja)
        })
        .count();
    (de_la_sesion.last().map(hora_del_encargo), abiertos)
}

/// Si un encargo con LATIDO `hora` cuenta para la sesión de un ayudante anotado en `anotado`:
/// Gestor Agentes lo anota de nuevo en «## Papeles» cada vez que lo lanza, con la hora local en el
/// mismo formato que el LATIDO, así que un encargo anterior a la anotación es de otra sesión. Sin
/// fecha de anotación, o un encargo sin hora, cuenta.
#[must_use]
pub fn es_de_esta_sesion(hora: &str, anotado: Option<&str>) -> bool {
    hora == ENCARGO_SIN_HORA || anotado.is_none_or(|anotado| hora >= anotado)
}

/// El último LATIDO de una bandeja.
#[must_use]
pub fn ultimo_latido(bandeja: &str) -> Option<String> {
    bandeja.lines().rev().find_map(encargos::latido_de)
}

/// Escribe el equipo del proyecto de `gestor` (la carpeta .gestor/) leyendo estado.md, las bandejas
/// y lo anotado por los vigilantes, y comprobando los procesos.
#[must_use]
pub fn informe(gestor: &Path, procesos: &mut dyn Procesos) -> Vec<String> {
    let estado = leer(
        &gestor
            .join(contrato::CARPETA_CANAL)
            .join(contrato::ARCHIVO_ESTADO),
    );
    let Equipo { jefe, ayudantes } = papeles::equipo(&estado);
    let bandeja_del_jefe = jefe
        .as_ref()
        .map(|jefe| bandeja_de(gestor, &jefe.identidad))
        .unwrap_or_default();
    let jefe = jefe.map(|anotado| conocer(gestor, anotado, &bandeja_del_jefe, procesos));
    let ayudantes: Vec<Miembro> = ayudantes
        .into_iter()
        .map(|anotado| {
            let propia = bandeja_de(gestor, &anotado.identidad);
            let (encargo, abiertos) = Identidad::leer(&anotado.identidad)
                .map(|identidad| {
                    encargos_de_la_sesion(
                        &bandeja_del_jefe,
                        &identidad,
                        anotado.fecha.as_deref(),
                        &propia,
                    )
                })
                .unwrap_or_default();
            Miembro {
                encargo_del_jefe: encargo,
                encargos_abiertos: abiertos,
                ..conocer(gestor, anotado, &propia, procesos)
            }
        })
        .collect();
    lineas(jefe.as_ref(), &ayudantes)
}

/// Nombre de los archivos de un agente, como «claude2»; vacío si la identidad no vale.
fn nombre_de(identidad: &str) -> String {
    Identidad::leer(identidad)
        .map(|identidad| identidad.nombre_de_archivos())
        .unwrap_or_default()
}

/// Bandeja del agente de ese nombre.
fn bandeja(gestor: &Path, nombre: &str) -> std::path::PathBuf {
    gestor
        .join(contrato::CARPETA_CANAL)
        .join(format!("{nombre}{}", contrato::EXTENSION_DEL_CANAL))
}

/// Texto de la bandeja del agente de esa identidad, o vacío si no se puede leer.
fn bandeja_de(gestor: &Path, identidad: &str) -> String {
    leer(&bandeja(gestor, &nombre_de(identidad)))
}

/// Lo que se sabe de un agente anotado, con el texto de su bandeja, `propia`.
fn conocer(
    gestor: &Path,
    anotado: PapelAnotado,
    propia: &str,
    procesos: &mut dyn Procesos,
) -> Miembro {
    let nombre = nombre_de(&anotado.identidad);
    let carpeta = recuerdo::carpeta(gestor, &nombre);
    let rastro = RastroDelAgente {
        vigilante: vivo::proceso_anotado(&leer(&carpeta.join(ARCHIVO_VIVO))),
        sesion: vivo::proceso_anotado(&leer(&carpeta.join(ARCHIVO_DE_SESION))),
    };
    Miembro {
        anotado,
        sesion: estado_de_la_sesion(rastro, &mut |marcado| procesos::vivo(procesos, marcado)),
        ultimo_latido: ultimo_latido(propia),
        encargo_del_jefe: None,
        encargos_abiertos: 0,
    }
}

/// Texto de un archivo, o vacío si no se puede leer.
fn leer(ruta: &Path) -> String {
    fs::read(ruta)
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .unwrap_or_default()
}
