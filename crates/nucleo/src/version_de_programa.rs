//! Versión de un programa instalado y si hay otra más nueva publicada.
//!
//! Programator se instala como carpeta portable: una versión nueva suele ir a otra carpeta, y la
//! ruta del perfil sigue apuntando a la antigua. En Windows, su ejecutable lleva la versión en el
//! recurso de versión (VS_VERSIONINFO), en la cadena ProductVersion codificada en UTF-16LE
//! (https://learn.microsoft.com/windows/win32/menurc/stringfileinfo-block); comprobado en
//! programator.exe 0.12.0. Los ejecutables de Linux no llevan ese recurso; para ellos, y para un
//! ejecutable de Windows sin el recurso, se pregunta al propio programa con `--version`
//! ([`version_por_orden`]). La lectura de las dos respuestas es lógica pura: los bytes y la salida
//! llegan ya leídos.

use std::ffi::OsString;
use std::path::Path;

use crate::actualizaciones::Version;
use crate::git::EjecutorDeProcesos;

/// Opción con que Programator escribe su versión y termina sin arrancar su ciclo
/// (`OPCION_VERSION` en
/// https://github.com/celtidcs/Programator/blob/v1.4.0/src/argumentos.rs).
pub const OPCION_DE_VERSION: &str = "--version";

/// Lo que precede a la versión en la respuesta a [`OPCION_DE_VERSION`]: Programator 1.4.0
/// escribe «Programator 1.4.0» y un salto de línea, y sale con 0 (medido en Linux el
/// 2026-12-01 con el paquete de la release v1.4.0).
const NOMBRE_EN_LA_RESPUESTA: &str = "Programator ";

/// Lo que se espera a la respuesta de [`OPCION_DE_VERSION`]. Programator 1.4.0 responde en 3 ms
/// (medido en Linux el 2026-12-01); el margen cubre el primer arranque de un ejecutable recién
/// descargado, que el antivirus de Windows puede retener unos segundos, sin dejar esperando la
/// búsqueda de agentes si el programa no responde.
pub const PLAZO_DE_LA_VERSION: std::time::Duration = std::time::Duration::from_secs(5);

/// Nombre de la cadena del recurso con la versión del producto.
const CLAVE_DE_VERSION: &str = "ProductVersion";

/// Caracteres que se leen como mucho del valor, para no recorrer el archivo entero si el recurso
/// está dañado: «65535.65535.65535.65535» tiene 23.
const LARGO_MAXIMO_DEL_VALOR: usize = 32;

/// Versión que declara el recurso de versión del ejecutable, o nada si no lo lleva o no es una
/// versión de tres números. Acepta también la forma de cuatro números de Windows si el cuarto es
/// 0 («0.12.0.0»).
#[must_use]
pub fn version_en_recurso(bytes: &[u8]) -> Option<Version> {
    let clave = utf16(CLAVE_DE_VERSION);
    let inicio = bytes
        .windows(clave.len())
        .position(|ventana| ventana == clave)?
        + clave.len();
    let unidades: Vec<u16> = bytes[inicio..]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|par| u16::from_le_bytes(*par))
        .skip_while(|&unidad| unidad == 0)
        .take_while(|&unidad| unidad != 0)
        .take(LARGO_MAXIMO_DEL_VALOR)
        .collect();
    let texto = String::from_utf16(&unidades).ok()?;
    let texto = texto.trim();
    Version::desde_etiqueta(texto).or_else(|| Version::desde_etiqueta(texto.strip_suffix(".0")?))
}

/// Versión que declara la respuesta de Programator a [`OPCION_DE_VERSION`]: la primera línea que
/// es exactamente «Programator X.Y.Z». Nada si no hay ninguna: un Programator anterior que no
/// conoce la opción responde con un error, que no lleva esa línea.
#[must_use]
pub fn version_en_respuesta(salida: &str) -> Option<Version> {
    salida.lines().find_map(|linea| {
        Version::desde_etiqueta(linea.trim().strip_prefix(NOMBRE_EN_LA_RESPUESTA)?)
    })
}

/// Pregunta su versión al programa `ejecutable` con [`OPCION_DE_VERSION`], con el plazo y sin
/// ventana del `ejecutor`, desde la carpeta del propio ejecutable. Nada si no arranca, no termina
/// a tiempo, sale con un código distinto de 0 o su respuesta no trae la versión.
pub fn version_por_orden(ejecutor: &dyn EjecutorDeProcesos, ejecutable: &Path) -> Option<Version> {
    let programa = ejecutable.to_str()?;
    // Un nombre sin carpeta («programator») tiene de padre la ruta vacía, que no es una carpeta.
    let carpeta = ejecutable
        .parent()
        .filter(|padre| !padre.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let resultado = ejecutor
        .ejecutar(programa, &[OsString::from(OPCION_DE_VERSION)], carpeta)
        .ok()?;
    if resultado.codigo_de_salida != 0 {
        return None;
    }
    version_en_respuesta(&resultado.salida)
}

/// La versión publicada si es más nueva que la instalada; nada si no se sabe alguna de las dos.
#[must_use]
pub fn mas_nueva(instalada: Option<Version>, publicada: Option<Version>) -> Option<Version> {
    let instalada = instalada?;
    publicada.filter(|version| *version > instalada)
}

/// Bytes UTF-16LE de un texto ASCII.
fn utf16(texto: &str) -> Vec<u8> {
    texto.encode_utf16().flat_map(u16::to_le_bytes).collect()
}
