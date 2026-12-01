//! Paso de un proyecto al archivo único de instrucciones: recoge el texto propio del proyecto que
//! haya en sus archivos de instrucciones anteriores (CLAUDE.md, AGENTS.md y GEMINI.md) y compone
//! con él el archivo propio del proyecto, .gestor/instrucciones-del-proyecto.md.
//!
//! Es lógica pura: recibe los textos ya leídos y devuelve el texto nuevo, sin tocar el disco. La
//! regla que la gobierna es no perder nada del proyecto. Se descarta solo lo que se reconoce con
//! seguridad como escrito por la aplicación (sus regiones, sus plantillas completas y los textos
//! que dejaba fuera de las regiones) y el bloque de la unidad de trabajo, que ya llega con las
//! normas de la carpeta proyecto. Todo lo demás es del proyecto y pasa, sin párrafos repetidos,
//! al archivo propio como texto normal, sin bloque que consolidar.
//! Si un archivo tiene las marcas dañadas, su texto pasa entero.
//!
//! Para reconocer lo que escribió la aplicación se usan, además, las huellas de los párrafos de
//! todas las plantillas de instrucciones que ha tenido ([`HuellasDeParrafos`]). Con ellas se
//! resuelven también los bloques pendientes que dejaron versiones anteriores
//! ([`resolver_bloque_pendiente`]).

use std::collections::HashSet;

use crate::instrucciones::analizador::{self, Segmento};
use crate::instrucciones::{formato, huella, marcas};

/// Regiones que se reconocen en un archivo de instrucciones anterior. Todas se descartan salvo
/// el legado, cuyo contenido es texto del proyecto pendiente de revisar.
const REGIONES_RECONOCIDAS: [&str; 6] = [
    marcas::CABECERA,
    marcas::NUCLEO_COMUN,
    marcas::ENTORNO,
    marcas::PUNTERO,
    marcas::UNIDAD_DE_TRABAJO,
    marcas::LEGADO,
];

/// Apertura de un marcador de plantilla, como {{FECHA}}.
const APERTURA_DE_MARCADOR: &str = "{{";
/// Inicio de una línea de huellas con un párrafo completo.
const LINEA_COMPLETA: &str = "c ";
/// Inicio de una línea de huellas con un prefijo: longitud en bytes y huella.
const LINEA_DE_PREFIJO: &str = "p ";
/// Inicio de cada línea de la lista de archivados.
const INICIO_DE_ARCHIVADO: &str = "- ";
/// Separador entre el origen y el destino en la lista de archivados.
const SEPARADOR_DE_ARCHIVADO: &str = ", ahora en ";

/// Huellas SHA-256 de los párrafos de las plantillas de instrucciones que ha tenido la
/// aplicación, generadas aparte a partir de sus plantillas: el párrafo completo, o el
/// prefijo anterior a un marcador {{...}} con su longitud en bytes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HuellasDeParrafos {
    /// Huellas de párrafos completos, normalizados para comparar.
    pub completas: HashSet<String>,
    /// Longitud en bytes y huella de los prefijos.
    pub prefijos: Vec<(usize, String)>,
}

impl HuellasDeParrafos {
    /// Lee el archivo de huellas. Las líneas que no tienen la forma esperada se ignoran.
    #[must_use]
    pub fn leer(texto: &str) -> Self {
        let mut huellas = Self::default();
        for linea in texto.lines() {
            if let Some(completa) = linea.strip_prefix(LINEA_COMPLETA) {
                huellas.completas.insert(completa.trim().to_owned());
            } else if let Some(prefijo) = linea.strip_prefix(LINEA_DE_PREFIJO) {
                let mut partes = prefijo.split_whitespace();
                if let (Some(Ok(bytes)), Some(valor)) =
                    (partes.next().map(str::parse::<usize>), partes.next())
                {
                    huellas.prefijos.push((bytes, valor.to_owned()));
                }
            }
        }
        huellas
    }

    /// Si el párrafo, normalizado para comparar, es de una plantilla de la aplicación.
    #[must_use]
    pub fn reconoce(&self, parrafo: &str) -> bool {
        self.completas.contains(&huella::calcular(parrafo))
            || self.prefijos.iter().any(|(bytes, valor)| {
                parrafo
                    .get(..*bytes)
                    .is_some_and(|prefijo| huella::calcular(prefijo) == *valor)
            })
    }
}

/// Un archivo de instrucciones anterior, ya leído y con los saltos normalizados a \n.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArchivoAnterior<'a> {
    /// Ruta relativa al proyecto, por ejemplo «GEMINI.md».
    pub ruta_relativa: &'a str,
    /// Texto completo del archivo.
    pub texto: &'a str,
}

/// Lo que la aplicación escribió en versiones anteriores y no es del proyecto.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TextosDeLaAplicacion {
    /// Plantillas completas de archivo, normalizadas con
    /// [`formato::normalizar_para_comparar`]. Un archivo igual a una de ellas no aporta nada.
    pub plantillas_completas: Vec<String>,
    /// Textos que la aplicación dejaba fuera de sus regiones. Cada uno de sus párrafos se
    /// reconoce y se descarta; si un párrafo lleva un marcador {{...}}, basta con que coincida
    /// lo que hay antes del marcador.
    pub textos_sueltos: Vec<String>,
    /// Huellas de los párrafos de todas las plantillas de instrucciones anteriores.
    pub huellas: HuellasDeParrafos,
}

/// Texto propio del proyecto recogido de sus archivos anteriores.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TextoPropio {
    /// Párrafos en el orden en que aparecen, sin repetidos y con las marcas de región
    /// desactivadas para que no rompan el bloque que los contiene.
    pub parrafos: Vec<String>,
    /// Archivos cuyas marcas estaban dañadas; su texto se ha recogido entero.
    pub archivos_con_marcas_danadas: Vec<String>,
}

impl TextoPropio {
    /// Indica si no se ha recogido nada.
    #[must_use]
    pub fn esta_vacio(&self) -> bool {
        self.parrafos.is_empty()
    }
}

/// Archivo del sistema anterior que la aplicación ha llevado al archivo de .gestor/.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Archivado {
    /// Ruta relativa que tenía.
    pub origen: String,
    /// Ruta relativa donde está ahora.
    pub destino: String,
}

/// Recoge el texto propio del proyecto de sus archivos de instrucciones anteriores, en el orden
/// recibido.
#[must_use]
pub fn recoger(archivos: &[ArchivoAnterior<'_>], conocidos: &TextosDeLaAplicacion) -> TextoPropio {
    let parrafos_de_la_aplicacion = parrafos_reconocibles(conocidos);
    let mut vistos: HashSet<String> = HashSet::new();
    let mut propio = TextoPropio::default();

    for archivo in archivos {
        let texto = formato::normalizar(archivo.texto);
        if es_plantilla_completa(&texto, conocidos) {
            continue;
        }
        let lineas = match analizador::analizar(&texto, &REGIONES_RECONOCIDAS) {
            Ok(segmentos) => lineas_del_proyecto(segmentos),
            Err(_) => {
                propio
                    .archivos_con_marcas_danadas
                    .push(archivo.ruta_relativa.to_owned());
                texto.split('\n').map(str::to_owned).collect()
            }
        };
        for parrafo in en_parrafos(&lineas) {
            let clave = formato::normalizar_para_comparar(&parrafo);
            if es_de_la_aplicacion(&clave, &parrafos_de_la_aplicacion)
                || conocidos.huellas.reconoce(&clave)
                || !vistos.insert(clave)
            {
                continue;
            }
            propio.parrafos.push(marcas::neutralizar(&parrafo));
        }
    }
    propio
}

/// Compone el archivo propio del proyecto: el texto inicial y, si hay algo, el texto anterior
/// del proyecto y la lista de archivos archivados, como texto normal, sin marcas.
///
/// `encabezado` es el encabezado de ese texto, ya con su fecha. `aviso_de_archivados` es la frase
/// que presenta la lista de archivos archivados. Devuelve el texto con salto de línea final.
#[must_use]
pub fn componer_instrucciones_del_proyecto(
    inicial: &str,
    encabezado: &str,
    aviso_de_archivados: &str,
    propio: &TextoPropio,
    archivados: &[Archivado],
) -> String {
    let inicial = inicial.trim_end_matches('\n');
    match texto_anterior(encabezado, aviso_de_archivados, propio, archivados) {
        Some(anterior) => format!("{inicial}\n\n{anterior}\n"),
        None => format!("{inicial}\n"),
    }
}

/// El texto anterior del proyecto: el encabezado, los párrafos y la lista de archivados, sin salto
/// final. Nada si no hay párrafos ni archivados.
fn texto_anterior(
    encabezado: &str,
    aviso_de_archivados: &str,
    propio: &TextoPropio,
    archivados: &[Archivado],
) -> Option<String> {
    if propio.esta_vacio() && archivados.is_empty() {
        return None;
    }
    let mut partes: Vec<String> = vec![encabezado.trim_end_matches('\n').to_owned()];
    partes.extend(propio.parrafos.iter().cloned());
    if !archivados.is_empty() {
        let lista: Vec<String> = archivados
            .iter()
            .map(|a| {
                format!(
                    "{INICIO_DE_ARCHIVADO}{}{SEPARADOR_DE_ARCHIVADO}{}",
                    a.origen, a.destino
                )
            })
            .collect();
        partes.push(format!(
            "{}\n\n{}",
            aviso_de_archivados.trim_end_matches('\n'),
            lista.join("\n")
        ));
    }
    Some(partes.join("\n\n"))
}

/// Resuelve el bloque pendiente de consolidar (`GESTOR:LEGADO`) que dejó una versión anterior en
/// el archivo propio `texto`: quita lo que es de la aplicación y deja el resto como texto normal,
/// con el `encabezado` y la lista de archivados, si la había, presentada con
/// `aviso_de_archivados`. Si no queda nada, quita el bloque entero. Devuelve el texto nuevo, con
/// salto final, o nada si no hay bloque o las marcas están dañadas.
#[must_use]
pub fn resolver_bloque_pendiente(
    texto: &str,
    conocidos: &TextosDeLaAplicacion,
    encabezado: &str,
    aviso_de_archivados: &str,
) -> Option<String> {
    let segmentos = analizador::analizar(&formato::normalizar(texto), &[marcas::LEGADO]).ok()?;
    let mut con_bloque = false;
    let mut partes: Vec<String> = Vec::new();
    let parrafos_de_la_aplicacion = parrafos_reconocibles(conocidos);
    for segmento in segmentos {
        match segmento {
            Segmento::TextoLibre(lineas) => {
                let libre = lineas.join("\n");
                if !libre.trim().is_empty() {
                    partes.push(libre.trim_matches('\n').to_owned());
                }
            }
            Segmento::Region(region) => {
                con_bloque = true;
                let mut propio = TextoPropio::default();
                let mut archivados = Vec::new();
                for parrafo in en_parrafos(&region.lineas) {
                    let clave = formato::normalizar_para_comparar(&parrafo);
                    if let Some(lista) = lista_de_archivados(&parrafo) {
                        archivados.extend(lista);
                    } else if !es_de_la_aplicacion(&clave, &parrafos_de_la_aplicacion)
                        && !conocidos.huellas.reconoce(&clave)
                    {
                        propio.parrafos.push(parrafo);
                    }
                }
                partes.extend(texto_anterior(
                    encabezado,
                    aviso_de_archivados,
                    &propio,
                    &archivados,
                ));
            }
        }
    }
    con_bloque.then(|| format!("{}\n", partes.join("\n\n")))
}

/// La lista de archivados que escribe [`componer_instrucciones_del_proyecto`], si `parrafo` lo es:
/// todas sus líneas son «- origen, ahora en destino».
fn lista_de_archivados(parrafo: &str) -> Option<Vec<Archivado>> {
    parrafo
        .lines()
        .map(|linea| {
            let (origen, destino) = linea
                .strip_prefix(INICIO_DE_ARCHIVADO)?
                .split_once(SEPARADOR_DE_ARCHIVADO)?;
            Some(Archivado {
                origen: origen.to_owned(),
                destino: destino.to_owned(),
            })
        })
        .collect()
}

/// Indica si el archivo entero es una plantilla antigua de la aplicación o está vacío.
fn es_plantilla_completa(texto: &str, conocidos: &TextosDeLaAplicacion) -> bool {
    let normalizado = formato::normalizar_para_comparar(texto);
    normalizado.is_empty() || conocidos.plantillas_completas.contains(&normalizado)
}

/// Líneas que pertenecen al proyecto: el texto libre y el contenido de los bloques de legado.
fn lineas_del_proyecto(segmentos: Vec<Segmento>) -> Vec<String> {
    segmentos
        .into_iter()
        .flat_map(|segmento| match segmento {
            Segmento::TextoLibre(lineas) => lineas,
            Segmento::Region(region) if region.id == marcas::LEGADO => {
                let mut lineas = region.lineas;
                lineas.push(String::new());
                lineas
            }
            Segmento::Region(_) => vec![String::new()],
        })
        .collect()
}

/// Agrupa líneas en párrafos separados por líneas en blanco, sin espacios finales.
fn en_parrafos(lineas: &[String]) -> Vec<String> {
    lineas
        .split(|linea| linea.trim().is_empty())
        .filter(|grupo| !grupo.is_empty())
        .map(|grupo| {
            grupo
                .iter()
                .map(|linea| linea.trim_end())
                .collect::<Vec<_>>()
                .join("\n")
        })
        .collect()
}

/// Párrafos de los textos sueltos de la aplicación, normalizados para comparar.
fn parrafos_reconocibles(conocidos: &TextosDeLaAplicacion) -> Vec<String> {
    conocidos
        .textos_sueltos
        .iter()
        .flat_map(|texto| {
            let lineas: Vec<String> = formato::normalizar(texto)
                .split('\n')
                .map(str::to_owned)
                .collect();
            en_parrafos(&lineas)
        })
        .map(|parrafo| formato::normalizar_para_comparar(&parrafo))
        .filter(|parrafo| !parrafo.is_empty())
        .collect()
}

/// Indica si un párrafo, normalizado para comparar, es uno de los de la aplicación. Si el de la
/// aplicación lleva un marcador, basta con que coincida todo lo que hay antes del marcador.
fn es_de_la_aplicacion(parrafo: &str, de_la_aplicacion: &[String]) -> bool {
    de_la_aplicacion
        .iter()
        .any(|conocido| match conocido.split_once(APERTURA_DE_MARCADOR) {
            Some((prefijo, _)) if !prefijo.trim().is_empty() => parrafo.starts_with(prefijo),
            _ => parrafo == conocido,
        })
}
