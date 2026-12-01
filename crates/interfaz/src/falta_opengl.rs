//! Arranque en un Windows sin OpenGL 2.0.
//!
//! La ventana se dibuja con OpenGL 2.0 o superior. El adaptador básico de Windows (el de muchas
//! máquinas virtuales y escritorios remotos) solo da OpenGL 1.1, y entonces eframe termina con el
//! error «egui_glow requires opengl 2.0+». Se arregla con el complemento gratuito de Microsoft
//! «OpenCL, OpenGL, and Vulkan Compatibility Pack» (comprobado en una máquina virtual de Hyper-V
//! con el adaptador «Microsoft Hyper-V Video»). Este módulo reconoce ese error y da el texto y el
//! enlace con que la aplicación ofrece instalarlo; main.rs muestra el diálogo y abre la tienda.

use lanzador::Sistema;

/// Texto del error de eframe cuando el controlador no da OpenGL 2.0, en minúsculas.
const SENAL_DEL_ERROR: &str = "requires opengl 2.0";

/// Identificador del complemento en la Microsoft Store.
pub const ID_DEL_COMPLEMENTO: &str = "9NQPSL29BFFF";

/// Enlace que abre la ficha del complemento en la aplicación Microsoft Store.
pub const ENLACE_DE_LA_TIENDA: &str = "ms-windows-store://pdp/?ProductId=9NQPSL29BFFF";

/// Programa de Windows que abre el enlace con la aplicación que lo maneja.
pub const PROGRAMA_QUE_ABRE_EL_ENLACE: &str = "explorer.exe";

/// Pregunta que se hace cuando falta OpenGL 2.0.
pub const PREGUNTA: &str = "Este equipo no da OpenGL 2.0, que la ventana necesita para dibujarse. \
Pasa con el adaptador gráfico básico de Windows, el de muchas máquinas virtuales y escritorios remotos.\n\n\
Se arregla instalando el complemento gratuito de Microsoft «OpenCL, OpenGL, and Vulkan Compatibility Pack». \
¿Quieres abrir ahora la Microsoft Store para instalarlo? Después vuelve a abrir Gestor Agentes.\n\n\
Si no tienes la tienda, en una terminal: winget install --id 9NQPSL29BFFF --source msstore";

/// Si `error` es el de eframe por falta de OpenGL 2.0 en Windows, donde el complemento lo arregla.
#[must_use]
pub fn es_falta_de_opengl(error: &str, sistema: Sistema) -> bool {
    sistema == Sistema::Windows && error.to_lowercase().contains(SENAL_DEL_ERROR)
}
