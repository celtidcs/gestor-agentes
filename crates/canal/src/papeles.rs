//! El equipo del proyecto según el apartado «## Papeles» de estado.md: quién es el Jefe de proyecto
//! y quiénes son los ayudantes. Lógica pura: recibe el texto y no toca el disco.
//!
//! Los agentes y Gestor Agentes escriben el apartado de tres formas, y las tres valen:
//! - la de la plantilla para el Jefe, «- Jefe de proyecto: Claude 2 (Director, 2026-11-16 13:56)»;
//! - la de la plantilla para los ayudantes, «- Ayudantes: Gemini 1 (Director, 2026-11-13 12:22),
//!   Codex 1 (…)»;
//! - la fechada de un agente, «- Claude 1, 2026-11-23 12:26:52: **ayudante** (…)».
//!
//! Si un agente aparece varias veces, vale la anotación con la fecha más reciente, no la que está
//! más abajo en el archivo (paso 5 del arranque de AGENTS.md). Una anotación sin fecha cuenta como
//! la más antigua; entre dos con la misma fecha, vale la de más abajo. Solo hay un Jefe: el de la
//! anotación de Jefe más reciente. Un Jefe relevado por otro se queda sin papel vigente.

use crate::apartados;
use crate::identidad::Identidad;

/// Título del apartado de los papeles en estado.md.
pub const APARTADO_PAPELES: &str = "## Papeles";

/// Principio de la línea del Jefe en la plantilla.
const LINEA_DEL_JEFE: &str = "- Jefe de proyecto:";

/// Principio de la línea de los ayudantes en la plantilla.
const LINEA_DE_AYUDANTES: &str = "- Ayudantes:";

/// Principio de una línea de la lista del apartado.
const VINETA: &str = "- ";

/// Hora que se supone a una fecha anotada sin hora, para poder compararla con las que la llevan.
const HORA_SIN_ANOTAR: &str = "00:00:00";

/// Largo de una fecha «AAAA-MM-DD».
const LARGO_DE_LA_FECHA: usize = 10;

/// Papel de un agente en el proyecto. Lo decide el Director.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Papel {
    /// Jefe de proyecto: solo hay uno.
    Jefe,
    /// Ayudante del Jefe.
    Ayudante,
}

impl Papel {
    /// Nombre del papel tal como lo escriben el arranque de AGENTS.md y Gestor Agentes.
    #[must_use]
    pub const fn nombre(self) -> &'static str {
        match self {
            Self::Jefe => "Jefe de proyecto",
            Self::Ayudante => "ayudante",
        }
    }
}

/// Una anotación de papel del apartado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PapelAnotado {
    /// Identidad del agente, como «Claude 2».
    pub identidad: String,
    /// Papel que le da la anotación.
    pub papel: Papel,
    /// Fecha y hora de la anotación, como «2026-11-22 09:21:23» (sin hora, «00:00:00»); nada si
    /// la anotación no lleva fecha.
    pub fecha: Option<String>,
    /// Posición de la línea en el apartado, para desempatar.
    posicion: usize,
}

impl PapelAnotado {
    /// Clave de orden: la fecha y, a igual fecha, la posición.
    fn orden(&self) -> (Option<&str>, usize) {
        (self.fecha.as_deref(), self.posicion)
    }
}

/// El equipo vigente del proyecto.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Equipo {
    /// El Jefe de proyecto, si hay alguno anotado.
    pub jefe: Option<PapelAnotado>,
    /// Los ayudantes, en el orden en que aparecen por primera vez en el apartado.
    pub ayudantes: Vec<PapelAnotado>,
}

/// El equipo vigente según el apartado de papeles de `estado`. Vacío si no hay apartado o no
/// anota a nadie.
#[must_use]
pub fn equipo(estado: &str) -> Equipo {
    let anotaciones = anotaciones(estado);
    let mut ultimas: Vec<PapelAnotado> = Vec::new();
    for anotacion in anotaciones {
        match ultimas
            .iter_mut()
            .find(|vista| vista.identidad == anotacion.identidad)
        {
            Some(vista) if anotacion.orden() >= vista.orden() => *vista = anotacion,
            Some(_) => {}
            None => ultimas.push(anotacion),
        }
    }
    let jefe = ultimas
        .iter()
        .filter(|anotada| anotada.papel == Papel::Jefe)
        .max_by(|una, otra| una.orden().cmp(&otra.orden()))
        .cloned();
    let ayudantes = ultimas
        .into_iter()
        .filter(|anotada| anotada.papel == Papel::Ayudante)
        .collect();
    Equipo { jefe, ayudantes }
}

/// Todas las anotaciones de papel del apartado, en su orden.
fn anotaciones(estado: &str) -> Vec<PapelAnotado> {
    let Some(lineas) = apartados::lineas(estado, APARTADO_PAPELES) else {
        return Vec::new();
    };
    let mut todas = Vec::new();
    for (posicion, linea) in lineas.iter().enumerate() {
        let linea = linea.trim();
        if let Some(resto) = linea.strip_prefix(LINEA_DEL_JEFE) {
            todas.extend(de_plantilla(resto, Papel::Jefe, posicion));
        } else if let Some(resto) = linea.strip_prefix(LINEA_DE_AYUDANTES) {
            todas.extend(
                elementos_de_lista(resto)
                    .into_iter()
                    .filter_map(|elemento| de_plantilla(elemento, Papel::Ayudante, posicion)),
            );
        } else {
            todas.extend(fechada(linea, posicion));
        }
    }
    todas
}

/// Anotación de la plantilla: la identidad hasta el primer paréntesis, punto o coma y la primera
/// fecha que aparezca. Nada si no empieza por una identidad («sin asignar», «ninguno anotado»).
fn de_plantilla(texto: &str, papel: Papel, posicion: usize) -> Option<PapelAnotado> {
    let nombre = texto
        .split(['(', '.', ',', ';'])
        .next()
        .unwrap_or_default()
        .trim();
    let identidad = Identidad::leer(nombre).ok()?;
    Some(PapelAnotado {
        identidad: identidad.to_string(),
        papel,
        fecha: primera_fecha(texto),
        posicion,
    })
}

/// Anotación fechada «- <Identidad>, <fecha>: **<papel>** …», o nada si la línea no lo es.
fn fechada(linea: &str, posicion: usize) -> Option<PapelAnotado> {
    let (nombre, resto) = linea.strip_prefix(VINETA)?.split_once(',')?;
    let identidad = Identidad::leer(nombre.trim()).ok()?;
    let papel = [Papel::Jefe, Papel::Ayudante]
        .into_iter()
        .find(|papel| resto.contains(&format!("**{}**", papel.nombre())))?;
    Some(PapelAnotado {
        identidad: identidad.to_string(),
        papel,
        fecha: primera_fecha(resto),
        posicion,
    })
}

/// Los elementos de una lista separada por comas, sin partir lo que va entre paréntesis.
fn elementos_de_lista(texto: &str) -> Vec<&str> {
    let mut elementos = Vec::new();
    let mut profundidad = 0_usize;
    let mut inicio = 0;
    for (indice, caracter) in texto.char_indices() {
        match caracter {
            '(' => profundidad += 1,
            ')' => profundidad = profundidad.saturating_sub(1),
            ',' if profundidad == 0 => {
                elementos.push(&texto[inicio..indice]);
                inicio = indice + caracter.len_utf8();
            }
            _ => {}
        }
    }
    elementos.push(&texto[inicio..]);
    elementos
}

/// La primera fecha «AAAA-MM-DD» del texto, con su hora «HH:MM» o «HH:MM:SS» si la sigue, como
/// «AAAA-MM-DD HH:MM:SS».
fn primera_fecha(texto: &str) -> Option<String> {
    let bytes = texto.as_bytes();
    (0..bytes.len()).find_map(|inicio| {
        let fecha = texto.get(inicio..inicio + LARGO_DE_LA_FECHA)?;
        if !es_fecha(fecha) {
            return None;
        }
        let hora = texto
            .get(inicio + LARGO_DE_LA_FECHA..)
            .and_then(|resto| resto.strip_prefix(' '))
            .and_then(hora_al_principio)
            .unwrap_or_else(|| HORA_SIN_ANOTAR.to_owned());
        Some(format!("{fecha} {hora}"))
    })
}

/// Si el texto tiene la forma «AAAA-MM-DD».
fn es_fecha(texto: &str) -> bool {
    texto.char_indices().all(|(indice, caracter)| match indice {
        4 | 7 => caracter == '-',
        _ => caracter.is_ascii_digit(),
    })
}

/// La hora «HH:MM» o «HH:MM:SS» con que empieza el texto, siempre con segundos.
fn hora_al_principio(texto: &str) -> Option<String> {
    let es_hora = |parte: &str| {
        parte.char_indices().all(|(indice, caracter)| match indice {
            2 | 5 => caracter == ':',
            _ => caracter.is_ascii_digit(),
        })
    };
    if let Some(completa) = texto.get(..8).filter(|parte| es_hora(parte)) {
        return Some(completa.to_owned());
    }
    texto
        .get(..5)
        .filter(|parte| es_hora(parte))
        .map(|parte| format!("{parte}:00"))
}
