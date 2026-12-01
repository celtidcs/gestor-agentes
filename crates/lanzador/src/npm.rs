//! Lanzadores .cmd de npm en Windows.
//!
//! npm instala Claude Code y Codex CLI con un lanzador .cmd hecho por cmd-shim. Un .cmd solo se
//! ejecuta a través de cmd.exe, que vuelve a interpretar los argumentos: un `&`, un `%` o un `^`
//! en la ruta del proyecto o en el mensaje inicial cambian la orden. Para evitarlo, se lee el
//! lanzador y se abre directamente node con el guion de destino, que es lo que haría el .cmd.
//!
//! Formato del lanzador según el código de cmd-shim
//! (https://github.com/npm/cmd-shim/blob/main/lib/index.js, consultado el 2026-11-30): con
//! shebang de node, define `_prog` como `%dp0%\node.exe` si existe junto al .cmd y, si no, como
//! el programa del shebang, y ejecuta `"%_prog%" <argumentos> "%dp0%\<destino>" %*`. Si el
//! lanzador no tiene esa forma, o el programa o el guion no aparecen, se abre el .cmd como antes.

use std::path::PathBuf;

use crate::{EntornoDelSistema, Sistema};

/// Extensión de los lanzadores de npm en Windows, en minúsculas.
const EXTENSION_DEL_LANZADOR: &str = ".cmd";
/// Variable de cmd-shim con la carpeta del lanzador, terminada en barra invertida.
const CARPETA_DEL_LANZADOR: &str = "%dp0%\\";
/// Variable de cmd-shim con el programa que ejecuta el guion.
const PROGRAMA_DEL_LANZADOR: &str = "\"%_prog%\"";
/// Inicio de la línea de cmd-shim que asigna el programa.
const ASIGNACION_DEL_PROGRAMA: &str = "SET \"_prog=";
/// Argumentos que el lanzador reenvía tal cual.
const TODOS_LOS_ARGUMENTOS: &str = "%*";
/// Extensión de los programas en Windows.
const EXTENSION_DE_PROGRAMA: &str = ".exe";

/// Lo que ejecuta un lanzador de cmd-shim: el nombre del programa (como «node») y el guion,
/// relativo a la carpeta del lanzador y con barras invertidas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DestinoDelLanzador {
    /// Programa del shebang, sin extensión.
    pub programa: String,
    /// Guion relativo a la carpeta del lanzador.
    pub guion: String,
}

/// Programa que se abre y, si hace falta, el guion que va como primer argumento.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgramaDirecto {
    /// Programa que se abre.
    pub ruta: PathBuf,
    /// Guion que se pasa antes de los demás argumentos, si el programa es node.
    pub guion: Option<String>,
}

/// Lee el texto de un lanzador de cmd-shim. Nada si no tiene la forma esperada, o si entre el
/// programa y el guion hay argumentos propios.
#[must_use]
pub fn destino_del_lanzador(texto: &str) -> Option<DestinoDelLanzador> {
    let linea = texto.lines().find(|linea| {
        linea.contains(TODOS_LOS_ARGUMENTOS) && linea.contains(PROGRAMA_DEL_LANZADOR)
    })?;
    let (_, tras_el_programa) = linea.split_once(PROGRAMA_DEL_LANZADOR)?;
    let tras_el_programa = tras_el_programa.trim_start();
    let guion = tras_el_programa
        .strip_prefix('"')?
        .strip_prefix(CARPETA_DEL_LANZADOR)?;
    let (guion, resto) = guion.split_once('"')?;
    if resto.trim() != TODOS_LOS_ARGUMENTOS || guion.is_empty() {
        return None;
    }
    let programa = texto
        .lines()
        .filter_map(|linea| linea.trim().strip_prefix(ASIGNACION_DEL_PROGRAMA))
        .filter_map(|valor| valor.strip_suffix('"'))
        .find(|valor| !valor.starts_with(CARPETA_DEL_LANZADOR))?;
    let programa_valido = !programa.is_empty()
        && programa
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    programa_valido.then(|| DestinoDelLanzador {
        programa: programa.to_owned(),
        guion: guion.to_owned(),
    })
}

/// Cómo se abre `ejecutable`: si es un lanzador de npm en Windows que se entiende, su programa
/// (el que está junto al lanzador o, si no, el del PATH) con el guion; si no, él mismo.
#[must_use]
pub fn programa_directo(
    ejecutable: PathBuf,
    sistema: Sistema,
    entorno: &dyn EntornoDelSistema,
) -> ProgramaDirecto {
    directo(&ejecutable, sistema, entorno).unwrap_or(ProgramaDirecto {
        ruta: ejecutable,
        guion: None,
    })
}

/// El programa y el guion de un lanzador de npm, o nada si no lo es o no se entiende.
fn directo(
    ejecutable: &std::path::Path,
    sistema: Sistema,
    entorno: &dyn EntornoDelSistema,
) -> Option<ProgramaDirecto> {
    if sistema != Sistema::Windows {
        return None;
    }
    let texto_de_la_ruta = ejecutable.to_str()?;
    if !texto_de_la_ruta
        .to_ascii_lowercase()
        .ends_with(EXTENSION_DEL_LANZADOR)
    {
        return None;
    }
    // Rutas de Windows como texto: así se resuelven igual al planificar en cualquier sistema.
    let (carpeta, _) = texto_de_la_ruta.rsplit_once(['\\', '/'])?;
    let destino = destino_del_lanzador(&entorno.leer_texto(ejecutable)?)?;
    let guion = format!("{carpeta}\\{}", destino.guion);
    if !entorno.existe(std::path::Path::new(&guion)) {
        return None;
    }
    let junto = PathBuf::from(format!(
        "{carpeta}\\{}{EXTENSION_DE_PROGRAMA}",
        destino.programa
    ));
    let programa = if entorno.existe(&junto) {
        junto
    } else {
        entorno.buscar_en_path(&destino.programa, &[EXTENSION_DE_PROGRAMA])?
    };
    Some(ProgramaDirecto {
        ruta: programa,
        guion: Some(guion),
    })
}
