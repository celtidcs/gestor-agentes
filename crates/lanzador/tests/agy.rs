//! Barreras de la búsqueda del proyecto de agy por carpeta, con JSON del formato observado en
//! ~/.gemini/config/projects/.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, missing_docs)]

use std::path::Path;

use lanzador::agy::{
    buscar_proyecto, decidir_sin_formato, id_del_archivo, ids_del_texto, proyecto_de_la_carpeta,
    texto_de_ids, DecisionSinFormato, ProyectoDeAgy,
};

fn ids(lista: &[&str]) -> Vec<String> {
    lista.iter().map(|id| (*id).to_owned()).collect()
}

#[test]
fn sin_formato_usa_el_guardado_si_su_archivo_sigue() {
    assert_eq!(
        decidir_sin_formato(&ids(&["a", "b"]), Some("b"), Some(&ids(&["a"]))),
        DecisionSinFormato::Usar {
            id: "b".to_owned(),
            adoptado: false
        }
    );
}

#[test]
fn sin_formato_con_el_guardado_perdido_empieza_de_nuevo() {
    assert_eq!(
        decidir_sin_formato(&ids(&["a", "n"]), Some("perdido"), Some(&ids(&["a"]))),
        DecisionSinFormato::Nuevo {
            anotar: ids(&["a", "n"]),
            varios_nuevos: false
        }
    );
}

#[test]
fn sin_formato_adopta_solo_un_unico_nuevo() {
    assert_eq!(
        decidir_sin_formato(&ids(&["a", "n"]), None, Some(&ids(&["a"]))),
        DecisionSinFormato::Usar {
            id: "n".to_owned(),
            adoptado: true
        }
    );
    assert_eq!(
        decidir_sin_formato(&ids(&["a", "n1", "n2"]), None, Some(&ids(&["a"]))),
        DecisionSinFormato::Nuevo {
            anotar: ids(&["a", "n1", "n2"]),
            varios_nuevos: true
        }
    );
    assert_eq!(
        decidir_sin_formato(&ids(&["a"]), None, Some(&ids(&["a"]))),
        DecisionSinFormato::Nuevo {
            anotar: ids(&["a"]),
            varios_nuevos: false
        }
    );
}

#[test]
fn sin_formato_sin_anotacion_no_adopta_aunque_haya_uno() {
    assert_eq!(
        decidir_sin_formato(&ids(&["unico"]), None, None),
        DecisionSinFormato::Nuevo {
            anotar: ids(&["unico"]),
            varios_nuevos: false
        }
    );
}

#[test]
fn los_id_salen_del_nombre_del_archivo_y_de_la_anotacion() {
    assert_eq!(id_del_archivo("abc-123.json"), Some("abc-123"));
    assert_eq!(id_del_archivo("abc.txt"), None);
    assert_eq!(id_del_archivo(".json"), None);
    assert_eq!(id_del_archivo("abcjson"), None);
    assert_eq!(texto_de_ids(&ids(&["a", "b"])), "a\nb\n");
    assert_eq!(ids_del_texto(" a \r\n\nb\n"), ids(&["a", "b"]));
}

fn carpeta_suelta(id: &str, direccion: &str) -> String {
    format!(
        r#"{{"id": "{id}", "name": "x", "projectResources": {{"resources": [{{"folderUri": "{direccion}"}}]}}}}"#
    )
}

fn carpeta_git(id: &str, direccion: &str) -> String {
    format!(
        r#"{{"id": "{id}", "projectResources": {{"resources": [{{"gitFolder": {{"folderUri": "{direccion}"}}}}]}}}}"#
    )
}

#[test]
fn encuentra_la_carpeta_codificada_con_la_letra_en_minuscula() {
    let proyectos = [
        carpeta_suelta("otro", "file:///d%3A/Mis%20proyectos/Uno"),
        carpeta_suelta("buscado", "file:///d%3A/Mis%20proyectos/Dos"),
    ];
    assert_eq!(
        proyecto_de_la_carpeta(&proyectos, Path::new(r"D:\Mis proyectos\Dos")),
        Some("buscado".to_owned())
    );
}

#[test]
fn encuentra_la_carpeta_de_git_y_la_escrita_sin_codificar() {
    let proyectos = [
        carpeta_git("git", "file:///d%3A/Mis%20proyectos/Tres"),
        carpeta_suelta("crudo", "file://D:/Mis proyectos/Cuatro"),
    ];
    assert_eq!(
        proyecto_de_la_carpeta(&proyectos, Path::new(r"D:\Mis proyectos\Tres\")),
        Some("git".to_owned())
    );
    assert_eq!(
        proyecto_de_la_carpeta(&proyectos, Path::new("D:/Mis proyectos/Cuatro")),
        Some("crudo".to_owned())
    );
}

#[test]
fn una_subcarpeta_o_una_carpeta_parecida_no_valen() {
    let proyectos = [carpeta_suelta(
        "padre",
        "file:///d%3A/Mis%20proyectos/Cuatro",
    )];
    for carpeta in [
        r"D:\Mis proyectos\Cuatro\.gestor",
        r"D:\Mis proyectos\Cuatro2",
        r"E:\Mis proyectos\Cuatro",
    ] {
        assert_eq!(
            proyecto_de_la_carpeta(&proyectos, Path::new(carpeta)),
            None,
            "{carpeta}"
        );
    }
}

#[test]
fn en_linux_se_distinguen_mayusculas() {
    let proyectos = [carpeta_suelta("linux", "file:///home/u/Demo")];
    assert_eq!(
        proyecto_de_la_carpeta(&proyectos, Path::new("/home/u/Demo")),
        Some("linux".to_owned())
    );
    assert_eq!(
        proyecto_de_la_carpeta(&proyectos, Path::new("/home/u/demo")),
        None
    );
}

#[test]
fn los_json_ilegibles_o_sin_id_se_ignoran() {
    let proyectos = [
        "no es json".to_owned(),
        r#"{"projectResources": {"resources": [{"folderUri": "file:///home/u/Demo"}]}}"#.to_owned(),
        carpeta_suelta("bueno", "file:///home/u/Demo"),
    ];
    assert_eq!(
        proyecto_de_la_carpeta(&proyectos, Path::new("/home/u/Demo")),
        Some("bueno".to_owned())
    );
    assert_eq!(proyecto_de_la_carpeta(&[], Path::new("/home/u/Demo")), None);
}

#[test]
fn sin_proyecto_para_la_carpeta_falta_y_sin_ninguno_legible_es_ilegible() {
    let proyectos = [
        carpeta_suelta("uno", "file:///d%3A/Mis%20proyectos/Uno"),
        String::from("esto no es json"),
    ];
    assert_eq!(
        buscar_proyecto(&proyectos, Path::new(r"D:\Mis proyectos\Uno")),
        ProyectoDeAgy::Encontrado("uno".to_owned())
    );
    assert_eq!(
        buscar_proyecto(&proyectos, Path::new(r"D:\Mis proyectos\Otro")),
        ProyectoDeAgy::Falta
    );
    // Ningún proyecto, o ninguno con la forma conocida: no se sabe si la carpeta tiene el suyo.
    for ilegibles in [
        vec![],
        vec![String::from("esto no es json")],
        vec![String::from(r#"{"id": "x"}"#)],
        vec![String::from(
            r#"{"id": 7, "projectResources": {"resources": []}}"#,
        )],
        vec![String::from(r#"{"projectResources": {"resources": []}}"#)],
        vec![String::from(
            r#"{"id": "x", "projectResources": {"resources": {}}}"#,
        )],
    ] {
        assert_eq!(
            buscar_proyecto(&ilegibles, Path::new(r"D:\Mis proyectos\Uno")),
            ProyectoDeAgy::Ilegible,
            "{ilegibles:?}"
        );
    }
}
