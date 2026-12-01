//! Proyecto de Antigravity (agy) que corresponde a una carpeta.
//!
//! agy abre cada sesión en un proyecto suyo, que se elige con `--project <id o nombre>` (ayuda de
//! agy 1.5.12, `agy --help`). Sin esa opción usa su proyecto por defecto, aunque se abra en otra
//! carpeta: así trabajó un agente en otro proyecto el 2026-11-18. Cada proyecto es un JSON en
//! ~/.gemini/config/projects/ con su `id` y sus carpetas en `projectResources.resources[]`, como
//! `folderUri` o como `gitFolder.folderUri`. Formato observado en el equipo, no documentado.

use std::path::Path;

use canal::contrato::CARPETA_DE_GEMINI;
use canal::rutas::{self, Mayusculas};
use serde_json::Value;

/// Carpeta de los proyectos de agy, relativa a la carpeta personal.
pub const CARPETA_DE_PROYECTOS: [&str; 3] = [CARPETA_DE_GEMINI, "config", "projects"];

/// Prefijo de las direcciones de archivo.
const ESQUEMA_DE_ARCHIVO: &str = "file://";

/// Lo que se sabe del proyecto de agy de una carpeta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProyectoDeAgy {
    /// La carpeta tiene proyecto: su `id`.
    Encontrado(String),
    /// Los proyectos se leen y ninguno tiene la carpeta: agy puede crearlo con `--new-project`.
    Falta,
    /// No se entiende ningún proyecto (no hay, o su formato ha cambiado): se abre con
    /// `--new-project` y se anotan los que había, para adoptar en la apertura siguiente el único
    /// nuevo.
    Ilegible,
}

/// Busca el proyecto de la carpeta entre los textos de los JSON de proyectos de agy y dice si
/// está, si falta o si no se entiende ninguno.
#[must_use]
pub fn buscar_proyecto(proyectos: &[String], carpeta: &Path) -> ProyectoDeAgy {
    if let Some(id) = proyecto_de_la_carpeta(proyectos, carpeta) {
        return ProyectoDeAgy::Encontrado(id);
    }
    if proyectos.iter().any(|texto| se_entiende(texto)) {
        ProyectoDeAgy::Falta
    } else {
        ProyectoDeAgy::Ilegible
    }
}

/// Indica si un JSON tiene la forma de un proyecto de agy: `id` de texto y
/// `projectResources.resources` como lista.
fn se_entiende(texto: &str) -> bool {
    serde_json::from_str::<Value>(texto).is_ok_and(|valor| {
        valor.get("id").is_some_and(Value::is_string)
            && valor
                .get("projectResources")
                .and_then(|recursos| recursos.get("resources"))
                .is_some_and(Value::is_array)
    })
}

/// Busca, entre los textos de los JSON de proyectos de agy, el `id` del primero que tiene la
/// carpeta dada entre sus recursos. Los JSON que no se entienden se ignoran.
#[must_use]
pub fn proyecto_de_la_carpeta(proyectos: &[String], carpeta: &Path) -> Option<String> {
    let buscada = normalizar(&carpeta.to_string_lossy());
    proyectos.iter().find_map(|texto| {
        let valor: Value = serde_json::from_str(texto).ok()?;
        let id = valor.get("id")?.as_str()?.to_owned();
        let recursos = valor
            .get("projectResources")?
            .get("resources")?
            .as_array()?;
        recursos
            .iter()
            .filter_map(direccion_del_recurso)
            .any(|direccion| normalizar(&ruta_de_la_direccion(direccion)) == buscada)
            .then_some(id)
    })
}

/// La dirección de un recurso, sea carpeta suelta o carpeta de git.
fn direccion_del_recurso(recurso: &Value) -> Option<&str> {
    recurso
        .get("folderUri")
        .or_else(|| recurso.get("gitFolder")?.get("folderUri"))?
        .as_str()
}

/// Ruta de una dirección file://, con los %XX descodificados. En Windows quita la barra de
/// delante de la letra de unidad (file:///m:/...).
fn ruta_de_la_direccion(direccion: &str) -> String {
    let sin_esquema = direccion
        .strip_prefix(ESQUEMA_DE_ARCHIVO)
        .unwrap_or(direccion);
    let ruta = descodificar(sin_esquema);
    match ruta.strip_prefix('/') {
        Some(resto) if tiene_letra_de_unidad(resto) => resto.to_owned(),
        _ => ruta,
    }
}

/// Descodifica las secuencias %XX. Una secuencia mal formada se deja tal cual.
fn descodificar(texto: &str) -> String {
    let bytes = texto.as_bytes();
    let mut salida = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let par = bytes.get(i + 1..i + 3).and_then(|par| {
            std::str::from_utf8(par)
                .ok()
                .and_then(|hex| u8::from_str_radix(hex, 16).ok())
        });
        match (bytes[i], par) {
            (b'%', Some(byte)) => {
                salida.push(byte);
                i += 3;
            }
            (byte, _) => {
                salida.push(byte);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&salida).into_owned()
}

/// Forma comparable de una ruta: barras normales y sin barra final. Una ruta con letra de unidad
/// va en minúsculas, porque agy guarda la letra en minúscula y Windows no distingue mayúsculas.
fn normalizar(ruta: &str) -> String {
    let mayusculas = if tiene_letra_de_unidad(ruta) {
        Mayusculas::NoCuentan
    } else {
        Mayusculas::Cuentan
    };
    rutas::forma_comparable(ruta, mayusculas)
}

/// Indica si una ruta empieza por una letra de unidad, como «m:».
fn tiene_letra_de_unidad(ruta: &str) -> bool {
    let mut caracteres = ruta.chars();
    matches!(
        (caracteres.next(), caracteres.next()),
        (Some(letra), Some(':')) if letra.is_ascii_alphabetic()
    )
}

/// Archivo de la carpeta del agente donde se anotan los proyectos de agy que había al abrirlo con
/// `--new-project` sin entender sus proyectos.
pub const ARCHIVO_DE_PROYECTOS_ANTERIORES: &str = "agy-proyectos-antes.txt";
/// Archivo de la carpeta del agente con el id del proyecto de agy que se le adoptó.
pub const ARCHIVO_DEL_PROYECTO_ADOPTADO: &str = "agy-proyecto.txt";
/// Lo que la terminal enseña antes de abrir agy cuando han aparecido varios proyectos y no se sabe
/// cuál es el de la carpeta.
pub const AVISO_DE_VARIOS_PROYECTOS: &str = "Gestor Agentes: desde el último lanzamiento han \
aparecido varios proyectos de agy y no se sabe cuál es el de esta carpeta, así que agy se abre \
con un proyecto nuevo. Si sabes cuál es, escribe su id en el archivo agy-proyecto.txt de la \
carpeta de este agente, dentro de .gestor.";
/// Extensión de los archivos de proyecto de agy: ~/.gemini/config/projects/<project_id>.json,
/// según https://antigravity.google/docs/cli/conversations/ (consultada el 2026-12-01).
pub const EXTENSION_DE_PROYECTO: &str = "json";

/// Cómo se abre agy cuando no se entiende el contenido de ningún proyecto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DecisionSinFormato {
    /// Se abre con `--project <id>`. Si `adoptado`, el id se guarda como el de esta carpeta.
    Usar {
        /// Id del proyecto.
        id: String,
        /// Si es la primera vez y hay que guardarlo.
        adoptado: bool,
    },
    /// Se abre con `--new-project` y se anotan los id que hay, para reconocer el nuevo en el
    /// siguiente lanzamiento. Si `varios_nuevos`, no se pudo saber cuál era el de esta carpeta.
    Nuevo {
        /// Id que hay ahora.
        anotar: Vec<String>,
        /// Si aparecieron dos o más proyectos desde la anotación anterior.
        varios_nuevos: bool,
    },
}

/// Decide cómo abrir agy sin entender sus proyectos, solo por sus nombres de archivo (`ids`): el
/// id guardado si su archivo sigue; si no hay id guardado, el único proyecto aparecido desde la
/// anotación anterior (`antes`); y si no hay ninguno o hay varios, uno nuevo. Nunca adivina entre
/// varios. Si el proyecto guardado ya no existe, la anotación anterior no vale (otros proyectos
/// pueden haber aparecido desde entonces) y se empieza de nuevo.
#[must_use]
pub fn decidir_sin_formato(
    ids: &[String],
    guardado: Option<&str>,
    antes: Option<&[String]>,
) -> DecisionSinFormato {
    if let Some(id) = guardado {
        if ids.iter().any(|actual| actual == id) {
            return DecisionSinFormato::Usar {
                id: id.to_owned(),
                adoptado: false,
            };
        }
        return DecisionSinFormato::Nuevo {
            anotar: ids.to_vec(),
            varios_nuevos: false,
        };
    }
    let nuevos: Vec<&String> = antes
        .map(|antes| ids.iter().filter(|id| !antes.contains(id)).collect())
        .unwrap_or_default();
    match nuevos.as_slice() {
        [unico] => DecisionSinFormato::Usar {
            id: (*unico).clone(),
            adoptado: true,
        },
        varios => DecisionSinFormato::Nuevo {
            anotar: ids.to_vec(),
            varios_nuevos: varios.len() > 1,
        },
    }
}

/// Id de un proyecto por el nombre de su archivo: sin la extensión `.json`. Nada si es otro
/// archivo.
#[must_use]
pub fn id_del_archivo(nombre: &str) -> Option<&str> {
    nombre
        .strip_suffix(EXTENSION_DE_PROYECTO)
        .and_then(|resto| resto.strip_suffix('.'))
        .filter(|id| !id.is_empty())
}

/// Texto de una anotación de id, uno por línea.
#[must_use]
pub fn texto_de_ids(ids: &[String]) -> String {
    ids.iter().map(|id| format!("{id}\n")).collect()
}

/// Id de una anotación: una por línea, sin espacios y sin líneas vacías.
#[must_use]
pub fn ids_del_texto(texto: &str) -> Vec<String> {
    texto
        .lines()
        .map(str::trim)
        .filter(|linea| !linea.is_empty())
        .map(str::to_owned)
        .collect()
}
