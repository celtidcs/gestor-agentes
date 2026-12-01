//! Vigila que la documentación de la biblioteca hable de lo que hace la biblioteca y no del
//! proceso interno con que se escribe: ni el README ni los comentarios de documentación del
//! código y del ejemplo de referencia pueden nombrar las técnicas del desarrollo ni presentar
//! como autor a una herramienta numerada. Lee los archivos desde la carpeta del paquete y no
//! necesita red.
//!
//! La biblioteca trata de los agentes de programación de consola, así que, a diferencia de otras,
//! aquí las palabras agente, Claude o Codex son legítimas: lo que delata el proceso interno es
//! una identidad numerada, como el nombre de una de esas herramientas seguido de un número.

use std::path::Path;

/// Palabras que no pueden aparecer en la documentación: delatan el proceso interno con que se
/// escribió. Se comparan en minúsculas y como palabra completa, para no confundirlas con otras
/// más largas que empiezan igual. Los papeles de quienes lo hicieron ya los veta, en toda la
/// biblioteca, la prueba de datos privados con su lista común.
const PALABRAS_DEL_PROCESO_INTERNO: [&str; 4] = ["mutación", "mutaciones", "bandeja", "bandejas"];

/// Nombres de herramientas que, seguidos de un número suelto, son la identidad de quien
/// escribió algo y no la herramienta de la que trata la biblioteca. Un nombre pegado a la cifra,
/// como el de la carpeta .claude2, es un nombre de carpeta y no cuenta.
const HERRAMIENTAS_CON_IDENTIDAD: [&str; 4] = ["claude", "codex", "gemini", "agy"];

/// Qué rastro interno lleva un texto, si lleva alguno.
fn rastro_interno(texto: &str) -> Option<String> {
    let minusculas = texto.to_lowercase();
    let palabras: Vec<&str> = minusculas
        .split(|c: char| !c.is_alphanumeric())
        .filter(|palabra| !palabra.is_empty())
        .collect();
    if let Some(palabra) = palabras
        .iter()
        .find(|palabra| PALABRAS_DEL_PROCESO_INTERNO.contains(*palabra))
    {
        return Some(format!("la palabra «{palabra}»"));
    }
    palabras
        .windows(2)
        .find(|par| {
            HERRAMIENTAS_CON_IDENTIDAD.contains(&par[0])
                && par[1].chars().all(|c| c.is_ascii_digit())
        })
        .map(|par| format!("la identidad «{} {}»", par[0], par[1]))
}

/// Las líneas de documentación de un archivo de código: las que empiezan por tres barras o
/// por dos barras y una exclamación, sin ese prefijo.
fn lineas_de_documentacion(codigo: &str) -> Vec<(usize, String)> {
    codigo
        .lines()
        .enumerate()
        .filter_map(|(indice, linea)| {
            let recortada = linea.trim_start();
            recortada
                .strip_prefix("///")
                .or_else(|| recortada.strip_prefix("//!"))
                .map(|resto| (indice + 1, resto.to_string()))
        })
        .collect()
}

/// Las quejas de un texto de documentación, con su origen y su línea.
fn quejas_de(origen: &str, lineas: Vec<(usize, String)>) -> Vec<String> {
    let mut quejas = Vec::new();
    for (numero, linea) in lineas {
        if let Some(motivo) = rastro_interno(&linea) {
            quejas.push(format!("{origen}:{numero}: {motivo}"));
        }
    }
    quejas
}

/// Los archivos de código de una carpeta del paquete, ordenados.
fn fuentes_de(carpeta: &Path) -> Vec<std::path::PathBuf> {
    let mut fuentes: Vec<_> = std::fs::read_dir(carpeta)
        .unwrap_or_else(|error| panic!("no se puede leer {}: {error}", carpeta.display()))
        .map(|entrada| entrada.expect("entrada legible").path())
        .filter(|ruta| ruta.extension().is_some_and(|e| e == "rs"))
        .collect();
    fuentes.sort();
    fuentes
}

/// El detector reconoce los rastros del proceso interno y deja pasar la prosa normal, también
/// la que nombra a las herramientas y sus carpetas, para que la barrera no pase en verde por no
/// saber reconocer nada ni salte con lo que la biblioteca tiene que decir.
#[test]
fn el_detector_de_rastros_internos_distingue_lo_prohibido() {
    for malo in [
        // Las identidades se parten en dos trozos para que este archivo no las contenga
        // enteras: la prueba de datos privados las busca en toda la biblioteca.
        concat!("Implementado por Claude", " 2."),
        concat!("Lo revisó Codex", " 1."),
        "Pasó dos mutaciones.",
        "Lo dejó en su bandeja.",
    ] {
        assert!(
            rastro_interno(malo).is_some(),
            "«{malo}» delata el proceso interno"
        );
    }
    for bueno in [
        "Busca las cuentas de los agentes de programación de consola.",
        "Claude Code y Codex CLI eligen la cuenta con una variable.",
        "La carpeta .claude2 es una cuenta de Claude Code.",
        "Se probó con Rust 1.99 en Windows y en Linux.",
        "cargo test",
    ] {
        assert!(
            rastro_interno(bueno).is_none(),
            "«{bueno}» es prosa y no delata nada"
        );
    }
}

/// El README y todos los comentarios de documentación del código y del ejemplo de referencia
/// hablan de la biblioteca, sin rastros del proceso interno con que se escribieron.
#[test]
fn la_documentacion_no_tiene_rastros_internos() {
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut quejas = Vec::new();

    let leer = |ruta: &Path| {
        std::fs::read_to_string(ruta)
            .unwrap_or_else(|error| panic!("no se puede leer {}: {error}", ruta.display()))
    };
    let readme = leer(&raiz.join("README.md"));
    quejas.extend(quejas_de(
        "README.md",
        readme
            .lines()
            .enumerate()
            .map(|(i, linea)| (i + 1, linea.to_string()))
            .collect(),
    ));

    let codigo = fuentes_de(&raiz.join("src"));
    assert!(codigo.len() >= 5, "faltan archivos de código: {codigo:?}");
    let ejemplos = fuentes_de(&raiz.join("examples"));
    assert!(!ejemplos.is_empty(), "falta el ejemplo de referencia");
    for (carpeta, fuentes) in [("src", codigo), ("examples", ejemplos)] {
        for fuente in fuentes {
            let nombre = format!(
                "{carpeta}/{}",
                fuente
                    .file_name()
                    .map(|n| n.to_string_lossy())
                    .unwrap_or_default()
            );
            quejas.extend(quejas_de(&nombre, lineas_de_documentacion(&leer(&fuente))));
        }
    }

    assert!(
        quejas.is_empty(),
        "la documentación no puede tener rastros del proceso interno:\n  - {}",
        quejas.join("\n  - ")
    );
}
