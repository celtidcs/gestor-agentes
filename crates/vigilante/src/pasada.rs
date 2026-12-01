//! Una pasada del vigilante: compara el canal de ahora con lo visto antes y dice qué ha cambiado y
//! con qué etiquetas. Lógica pura: los textos y lo visto llegan como argumentos.

use std::collections::{BTreeMap, BTreeSet};

use canal::acuses;
use canal::contrato;
use canal::encargos::{self, Encargo};
use canal::huella;
use canal::identidad::Identidad;
use canal::mutaciones;
use canal::papeles;

/// Archivo del canal con el estado común.
pub const ESTADO: &str = contrato::ARCHIVO_ESTADO;

/// Bandeja de Programator. Programator no recibe encargos de nadie por ella: lo que va «Para
/// <identidad>» en ella es su respuesta al encargo de esa identidad (acuerdo con el proyecto
/// Programator, 2026-11-22).
pub const BANDEJA_DE_PROGRAMATOR: &str = "programator.md";

/// Lo visto hasta la pasada anterior.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Visto {
    /// Huella de cada archivo vigilado, por nombre.
    pub archivos: BTreeMap<String, u64>,
    /// Huellas de los encargos para el agente que ya se le han avisado.
    pub encargos: BTreeSet<u64>,
    /// Huella de las mutaciones vivas avisadas, o nada si no había.
    pub mutaciones: Option<u64>,
    /// Huella de los ayudantes de «## Papeles» vistos por el Jefe, o nada si no es el Jefe o no
    /// hay ninguno.
    pub equipo: Option<u64>,
}

/// Un archivo que ha cambiado, con sus etiquetas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cambio {
    /// Nombre dentro de .gestor/canal/.
    pub archivo: String,
    /// Si trae un encargo nuevo para el agente.
    pub encargo: bool,
    /// Si trae mutaciones vivas nuevas o cambiadas.
    pub mutacion: bool,
    /// Si cambia los ayudantes del agente, que es el Jefe.
    pub equipo: bool,
}

impl Cambio {
    /// Si lleva alguna etiqueta.
    #[must_use]
    pub const fn etiquetado(&self) -> bool {
        self.encargo || self.mutacion || self.equipo
    }

    /// Si lo nuevo para el agente es la respuesta de Programator a un encargo suyo.
    #[must_use]
    pub fn respuesta_de_programator(&self) -> bool {
        self.encargo && self.archivo.eq_ignore_ascii_case(BANDEJA_DE_PROGRAMATOR)
    }

    /// Línea de aviso, como la escribían los guiones de la 3.5.1.
    #[must_use]
    pub fn linea(&self, identidad: &Identidad) -> String {
        let mut linea = format!("CANAL: ha cambiado .gestor/canal/{}", self.archivo);
        if self.respuesta_de_programator() {
            linea.push_str(&format!(" [RESPUESTA DE PROGRAMATOR PARA {identidad}]"));
        } else if self.encargo {
            linea.push_str(&format!(" [ENCARGO PARA {identidad}]"));
        }
        if self.mutacion {
            linea.push_str(" [MUTACION VIVA]");
        }
        if self.equipo {
            linea.push_str(" [EQUIPO CAMBIADO: ejecuta --equipo]");
        }
        linea
    }
}

/// Resultado de una pasada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resultado {
    /// Archivos cambiados, por orden de nombre.
    pub cambios: Vec<Cambio>,
    /// Lo visto tras esta pasada.
    pub visto: Visto,
}

impl Resultado {
    /// Si algún cambio lleva etiqueta.
    #[must_use]
    pub fn hay_etiquetas(&self) -> bool {
        self.cambios.iter().any(Cambio::etiquetado)
    }
}

/// Si un archivo de .gestor/canal/ se vigila para el agente cuya bandeja es `propia`: los .md
/// que no son la bandeja propia, la guía de Programator ni un histórico. No distingue mayúsculas.
#[must_use]
pub fn se_vigila(nombre: &str, propia: &str) -> bool {
    contrato::es_archivo_vivo_del_canal(nombre) && !nombre.eq_ignore_ascii_case(propia)
}

/// Lo visto en una primera pasada: todo lo de ahora, sin avisar de nada.
#[must_use]
pub fn primera(archivos: &[(String, String)], identidad: &Identidad) -> Visto {
    let mut visto = Visto::default();
    for (nombre, texto) in archivos {
        visto
            .archivos
            .insert(nombre.clone(), huella::de_texto(texto));
        visto.encargos.extend(
            encargos::encargos_para(texto, identidad)
                .iter()
                .map(|e| e.huella),
        );
        if nombre == ESTADO {
            visto.mutaciones = mutaciones::huella_de_las_vivas(texto);
            visto.equipo = huella_del_equipo(texto, identidad);
        }
    }
    visto
}

/// Huella de los ayudantes vigentes de `estado` (identidad y fecha de cada uno) si `identidad` es
/// el Jefe vigente; nada si no lo es o no hay ayudantes. Un agente lanzado de nuevo queda anotado
/// en «## Papeles», así que la huella cambia y el Jefe se entera aunque nadie le escriba.
#[must_use]
pub fn huella_del_equipo(estado: &str, identidad: &Identidad) -> Option<u64> {
    let equipo = papeles::equipo(estado);
    let jefe = equipo
        .jefe
        .and_then(|jefe| Identidad::leer(&jefe.identidad).ok())?;
    if jefe != *identidad || equipo.ayudantes.is_empty() {
        return None;
    }
    let lista: String = equipo
        .ayudantes
        .iter()
        .map(|ayudante| {
            format!(
                "{}|{}\n",
                ayudante.identidad,
                ayudante.fecha.as_deref().unwrap_or_default()
            )
        })
        .collect();
    Some(huella::de_texto(&lista))
}

/// Si el agente ya acusó el encargo en su bandeja `propia` (ver [`canal::acuses`]).
fn ya_acusado(encargo: &Encargo, propia: &str) -> bool {
    acuses::etiqueta(&encargo.primera_linea)
        .is_some_and(|etiqueta| acuses::acusado(&etiqueta, encargo.latido.as_deref(), propia))
}

/// Compara `archivos` (nombre y texto de cada archivo vigilado) con `antes`. `propia` es el texto
/// de la bandeja del agente: un encargo nuevo que ya acusó allí se da por visto sin avisar.
#[must_use]
pub fn comparar(
    antes: &Visto,
    archivos: &[(String, String)],
    identidad: &Identidad,
    propia: &str,
) -> Resultado {
    let mut visto = Visto {
        archivos: BTreeMap::new(),
        encargos: antes.encargos.clone(),
        mutaciones: antes.mutaciones,
        equipo: antes.equipo,
    };
    let mut cambios = Vec::new();
    let mut ordenados: Vec<&(String, String)> = archivos.iter().collect();
    ordenados.sort_by(|a, b| a.0.cmp(&b.0));
    for (nombre, texto) in ordenados {
        let huella_actual = huella::de_texto(texto);
        visto.archivos.insert(nombre.clone(), huella_actual);
        if antes.archivos.get(nombre) == Some(&huella_actual) {
            continue;
        }
        let mut encargo = false;
        for nuevo in encargos::encargos_para(texto, identidad) {
            if visto.encargos.insert(nuevo.huella) && !ya_acusado(&nuevo, propia) {
                encargo = true;
            }
        }
        let mut mutacion = false;
        let mut equipo = false;
        if nombre == ESTADO {
            let vivas = mutaciones::huella_de_las_vivas(texto);
            mutacion = vivas.is_some() && vivas != antes.mutaciones;
            visto.mutaciones = vivas;
            let ayudantes = huella_del_equipo(texto, identidad);
            equipo = ayudantes.is_some() && ayudantes != antes.equipo;
            visto.equipo = ayudantes;
        }
        cambios.push(Cambio {
            archivo: nombre.clone(),
            encargo,
            mutacion,
            equipo,
        });
    }
    Resultado { cambios, visto }
}
