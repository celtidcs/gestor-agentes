//! Sin OpenGL 2.0 en Windows, la aplicación reconoce el error de eframe y ofrece el
//! complemento de Microsoft en lugar de terminar con el mensaje técnico.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, missing_docs)]

use gestor_agentes::falta_opengl::{self, ENLACE_DE_LA_TIENDA, ID_DEL_COMPLEMENTO, PREGUNTA};
use lanzador::Sistema;

/// Mensaje con que terminaba la aplicación en una máquina virtual de Hyper-V sin el complemento.
const ERROR_VISTO: &str = "egui_glow: OpenGL: egui_glow requires opengl 2.0+.";

#[test]
fn reconoce_el_error_de_opengl_solo_en_windows() {
    assert!(falta_opengl::es_falta_de_opengl(
        ERROR_VISTO,
        Sistema::Windows
    ));
    assert!(falta_opengl::es_falta_de_opengl(
        &ERROR_VISTO.to_uppercase(),
        Sistema::Windows
    ));
    assert!(!falta_opengl::es_falta_de_opengl(
        ERROR_VISTO,
        Sistema::Linux
    ));
    assert!(!falta_opengl::es_falta_de_opengl(
        "no se puede leer ajustes.json",
        Sistema::Windows
    ));
}

#[test]
fn la_pregunta_y_el_enlace_llevan_el_complemento() {
    assert!(ENLACE_DE_LA_TIENDA.starts_with("ms-windows-store://pdp/?ProductId="));
    assert!(ENLACE_DE_LA_TIENDA.ends_with(ID_DEL_COMPLEMENTO));
    assert!(PREGUNTA.contains("OpenCL, OpenGL, and Vulkan Compatibility Pack"));
    assert!(PREGUNTA.contains(&format!(
        "winget install --id {ID_DEL_COMPLEMENTO} --source msstore"
    )));
}
