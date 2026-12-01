//! Permisos del arranque: lo que cada herramienta tiene autorizado por defecto en el proyecto.
//!
//! El arranque de AGENTS.md pide siempre lo mismo, casi todo lectura: saber la identidad, la fecha,
//! listar, ver el estado de git, escribir en .gestor/ y lanzar el vigilante del canal. Para que el
//! agente no lo pregunte en cada sesión, la preparación deja esas reglas, y solo esas, en el archivo
//! de permisos del proyecto de cada herramienta. Lo que el usuario ya tenga en ese archivo se
//! conserva; solo se añaden las reglas que faltan.
//!
//! Claude Code: `.claude/settings.local.json`, lista `permissions.allow`. Formato y sintaxis de las
//! reglas según https://code.claude.com/docs/en/permissions.md y
//! https://code.claude.com/docs/en/settings.md (consultadas el 2026-11-16): el archivo local del
//! proyecto se aplica sin el diálogo de confianza mientras git no lo siga; `Bash(orden *)` acepta
//! la orden sola y con argumentos; Monitor usa las mismas reglas que Bash; `Edit(/ruta/**)` se ancla
//! en la raíz del proyecto y cubre también Write.

use canal::contrato::{self, opciones_del_vigilante};
use serde_json::{Map, Value};

use crate::textos;

/// Clave de settings.local.json con los CLAUDE.md que Claude Code no carga: patrones glob contra
/// rutas absolutas, «at any settings layer: user, project, local, or managed policy»
/// (https://code.claude.com/docs/en/memory.md#exclude-specific-claude-md-files, consultada el
/// 2026-11-30).
pub const CLAVE_DE_EXCLUSIONES: &str = "claudeMdExcludes";

/// Gancho Stop de Claude Code que pasa el vigilante en modo --gancho al terminar cada turno: si hay
/// un encargo o una mutación viva nueva, Claude no termina y recibe el aviso, aunque su vigilante
/// en segundo plano no esté en marcha. Forma según https://code.claude.com/docs/en/hooks
/// (consultada el 2026-12-01): Stop no lleva matcher; cada grupo lleva «hooks» con entradas
/// «type», «command» y «args» (forma exec, que en Windows pide un .exe real); `${CLAUDE_PROJECT_DIR}`
/// es la raíz del proyecto donde empezó la sesión.
const EVENTO_DEL_GANCHO: &str = "Stop";
/// Variable con la que Claude Code da al gancho la raíz del proyecto.
const RAIZ_DEL_PROYECTO_EN_EL_GANCHO: &str = "${CLAUDE_PROJECT_DIR}";
/// Extensión del vigilante en Windows.
const EXTENSION_EN_WINDOWS: &str = ".exe";

/// El comando del gancho para el sistema en que se prepara el proyecto: el vigilante del
/// proyecto, en la ruta que fija el contrato del canal.
#[must_use]
pub fn comando_del_gancho(windows: bool) -> String {
    let extension = if windows { EXTENSION_EN_WINDOWS } else { "" };
    format!(
        "{RAIZ_DEL_PROYECTO_EN_EL_GANCHO}/{}/{}/{}{extension}",
        contrato::CARPETA_GESTOR,
        contrato::CARPETA_DEL_VIGILANTE,
        contrato::NOMBRE_DEL_VIGILANTE,
    )
}

/// Añade a `actual` el gancho Stop con `comando` si ningún gancho Stop lo lleva ya, conservando
/// los ganchos del usuario y el resto del archivo.
#[must_use]
pub fn fusionar_gancho(actual: Option<&str>, comando: &str) -> Fusion {
    let mut raiz = match objeto_raiz(actual) {
        Ok(raiz) => raiz,
        Err(fusion) => return fusion,
    };
    let ganchos = raiz
        .entry("hooks")
        .or_insert_with(|| Value::Object(Map::new()));
    let Value::Object(ganchos) = ganchos else {
        return Fusion::Ilegible(String::from(textos::GANCHOS_SIN_OBJETO));
    };
    let grupos = ganchos
        .entry(EVENTO_DEL_GANCHO)
        .or_insert_with(|| Value::Array(Vec::new()));
    let Value::Array(grupos) = grupos else {
        return Fusion::Ilegible(String::from(textos::GANCHOS_SIN_OBJETO));
    };
    let ya_esta = grupos.iter().any(|grupo| {
        grupo["hooks"]
            .as_array()
            .is_some_and(|entradas| entradas.iter().any(|e| e["command"] == comando))
    });
    if ya_esta {
        return Fusion::SinCambios;
    }
    grupos.push(serde_json::json!({
        "hooks": [{ "type": "command", "command": comando, "args": [opciones_del_vigilante::GANCHO] }]
    }));
    texto_nuevo(raiz)
}

/// El objeto raíz del archivo, `actual`, o un objeto vacío si no existe o está vacío. Si no es un
/// objeto JSON, la fusión que hay que devolver.
fn objeto_raiz(actual: Option<&str>) -> Result<Map<String, Value>, Fusion> {
    match actual.map(str::trim) {
        None | Some("") => Ok(Map::new()),
        Some(texto) => match serde_json::from_str::<Value>(texto) {
            Ok(Value::Object(mapa)) => Ok(mapa),
            Ok(_) => Err(Fusion::Ilegible(String::from(
                textos::PERMISOS_NO_ES_OBJETO,
            ))),
            Err(error) => Err(Fusion::Ilegible(error.to_string())),
        },
    }
}

/// El texto nuevo del archivo con el objeto `raiz`, con un salto de línea final.
fn texto_nuevo(raiz: Map<String, Value>) -> Fusion {
    match serde_json::to_string_pretty(&Value::Object(raiz)) {
        Ok(texto) => Fusion::Escribir(texto + "\n"),
        Err(error) => Fusion::Ilegible(error.to_string()),
    }
}

/// Nombre del archivo de instrucciones que Claude Code carga por su cuenta de las carpetas
/// superiores (https://code.claude.com/docs/en/large-codebases.md).
const NOMBRE_DEL_CLAUDE_MD: &str = "CLAUDE.md";

/// Archivo de permisos de Claude Code en el proyecto, relativo a la raíz.
pub const ARCHIVO_DE_CLAUDE: &str = ".claude/settings.local.json";

/// Reglas de Claude Code para el arranque, en el orden en que se añaden.
pub const REGLAS_DE_CLAUDE: [&str; 11] = [
    "Bash(echo $GESTOR_AGENTE $GESTOR_PROYECTO $PWD)",
    "Bash(date *)",
    "Bash(ls *)",
    "Bash(git status *)",
    "Bash(./.gestor/vigilante/gestor-vigilante *)",
    "PowerShell(Write-Output $env:GESTOR_AGENTE $env:GESTOR_PROYECTO $PWD.Path)",
    "PowerShell(Get-Date *)",
    "PowerShell(Get-ChildItem *)",
    "PowerShell(git status *)",
    "PowerShell(./.gestor/vigilante/gestor-vigilante *)",
    "Edit(/.gestor/**)",
];

/// Lo que hay que hacer con el archivo de permisos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fusion {
    /// Ya tiene todas las reglas: no se toca.
    SinCambios,
    /// Texto nuevo del archivo, con las reglas que faltaban añadidas.
    Escribir(String),
    /// El archivo existe pero no es un objeto JSON con la forma esperada: no se toca, y se avisa
    /// con este motivo.
    Ilegible(String),
}

/// Añade a `actual` (el texto del archivo, si existe) las `reglas` que falten en
/// `permissions.allow`, conservando el resto del archivo y el orden de sus claves.
#[must_use]
pub fn fusionar(actual: Option<&str>, reglas: &[&str]) -> Fusion {
    let mut raiz = match objeto_raiz(actual) {
        Ok(raiz) => raiz,
        Err(fusion) => return fusion,
    };
    let permisos = raiz
        .entry("permissions")
        .or_insert_with(|| Value::Object(Map::new()));
    let Value::Object(permisos) = permisos else {
        return Fusion::Ilegible(String::from(textos::PERMISOS_SIN_OBJETO_DE_PERMISOS));
    };
    let permitidas = permisos
        .entry("allow")
        .or_insert_with(|| Value::Array(Vec::new()));
    let Value::Array(permitidas) = permitidas else {
        return Fusion::Ilegible(String::from(textos::PERMISOS_SIN_LISTA_DE_PERMITIDOS));
    };
    let faltan: Vec<Value> = reglas
        .iter()
        .filter(|regla| !permitidas.iter().any(|v| v.as_str() == Some(regla)))
        .map(|regla| Value::String((*regla).to_owned()))
        .collect();
    if faltan.is_empty() && actual.is_some_and(|t| !t.trim().is_empty()) {
        return Fusion::SinCambios;
    }
    permitidas.extend(faltan);
    texto_nuevo(raiz)
}

/// Añade a `actual` los `patrones` que falten en [`CLAVE_DE_EXCLUSIONES`], conservando el resto
/// del archivo y el orden de sus claves.
#[must_use]
pub fn fusionar_exclusiones(actual: Option<&str>, patrones: &[String]) -> Fusion {
    let mut raiz = match objeto_raiz(actual) {
        Ok(raiz) => raiz,
        Err(fusion) => return fusion,
    };
    let lista = raiz
        .entry(CLAVE_DE_EXCLUSIONES)
        .or_insert_with(|| Value::Array(Vec::new()));
    let Value::Array(lista) = lista else {
        return Fusion::Ilegible(String::from(textos::EXCLUSIONES_SIN_LISTA));
    };
    let faltan: Vec<Value> = patrones
        .iter()
        .filter(|patron| !lista.iter().any(|v| v.as_str() == Some(patron.as_str())))
        .map(|patron| Value::String(patron.clone()))
        .collect();
    if faltan.is_empty() {
        return Fusion::SinCambios;
    }
    lista.extend(faltan);
    texto_nuevo(raiz)
}

/// Patrones que excluyen para Claude Code el CLAUDE.md de una carpeta superior, `ruta`: su ruta
/// absoluta con barras normales (en glob la barra invertida escapa), y la misma con la letra de
/// unidad en minúscula, por si Claude Code la normaliza así. Nada si el archivo no se llama
/// CLAUDE.md, porque solo ese lo carga Claude Code por su cuenta.
#[must_use]
pub fn patrones_de_exclusion(ruta: &std::path::Path) -> Vec<String> {
    let Some(normal) = ruta.to_str().map(|texto| texto.replace('\\', "/")) else {
        return Vec::new();
    };
    if normal.rsplit('/').next() != Some(NOMBRE_DEL_CLAUDE_MD) {
        return Vec::new();
    }
    let mut patrones = vec![normal.clone()];
    let mut letras = normal.chars();
    if let (Some(letra), Some(':')) = (letras.next(), letras.next()) {
        if letra.is_ascii_uppercase() {
            patrones.push(format!("{}{}", letra.to_ascii_lowercase(), &normal[1..]));
        }
    }
    patrones
}
