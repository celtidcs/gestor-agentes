//! Gestor Agentes: punto de entrada de la aplicación de escritorio. Compone las piezas de la
//! biblioteca y abre la ventana.

// En Windows es una aplicación de ventana: sin esto, cada arranque abriría también una consola.
#![windows_subsystem = "windows"]

use std::process::ExitCode;

use eframe::egui;
use gestor_agentes::arranque;
use gestor_agentes::aviso_de_version::{self, Avisar, AvisosAlArrancar, VERSION_INSTALADA};
use gestor_agentes::falta_opengl;
use gestor_agentes::icono;
use gestor_agentes::inspeccion;
use gestor_agentes::sistema::{MotorReal, ServiciosReales};
use gestor_agentes::tema;
use gestor_agentes::textos;
use gestor_agentes::trabajos::Trabajador;
use gestor_agentes::ventana::Ventana;
use lanzador::Sistema;
use nucleo::configuracion::Configuracion;

fn main() -> ExitCode {
    // La inspección sale antes de crear la ventana: no abre ninguna ni toca la carpeta de datos.
    let argumentos: Vec<String> = std::env::args().collect();
    if inspeccion::pedida(&argumentos) {
        std::process::exit(inspeccion::ejecutar(&argumentos));
    }
    match abrir() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) if falta_opengl::es_falta_de_opengl(&error.to_string(), Sistema::actual()) => {
            eprintln!("{}: {error}", textos::TITULO);
            ofrecer_el_complemento_de_opengl();
            ExitCode::FAILURE
        }
        Err(error) => {
            // Sin consola en Windows, el error se enseña también en un diálogo del sistema.
            eprintln!("{}: {error}", textos::TITULO);
            rfd::MessageDialog::new()
                .set_title(textos::TITULO)
                .set_description(error.to_string())
                .set_level(rfd::MessageLevel::Error)
                .show();
            ExitCode::FAILURE
        }
    }
}

/// Explica que falta OpenGL 2.0 y, si el usuario quiere, abre la ficha del complemento en la
/// Microsoft Store ([`falta_opengl`]). Si la tienda no se puede abrir, lo dice en otro diálogo.
fn ofrecer_el_complemento_de_opengl() {
    let respuesta = rfd::MessageDialog::new()
        .set_title(textos::TITULO)
        .set_description(falta_opengl::PREGUNTA)
        .set_level(rfd::MessageLevel::Warning)
        .set_buttons(rfd::MessageButtons::YesNo)
        .show();
    if respuesta != rfd::MessageDialogResult::Yes {
        return;
    }
    if let Err(error) = std::process::Command::new(falta_opengl::PROGRAMA_QUE_ABRE_EL_ENLACE)
        .arg(falta_opengl::ENLACE_DE_LA_TIENDA)
        .spawn()
    {
        rfd::MessageDialog::new()
            .set_title(textos::TITULO)
            .set_description(format!("{}: {error}", falta_opengl::ENLACE_DE_LA_TIENDA))
            .set_level(rfd::MessageLevel::Error)
            .show();
    }
}

/// Abre la ventana y espera a que se cierre.
fn abrir() -> Result<(), Box<dyn std::error::Error>> {
    let configuracion = Configuracion::new(arranque::carpeta_de_datos()?);
    let ajustes = configuracion.cargar_ajustes()?;
    let ajustes_del_aviso = ajustes.clone();
    let aplicacion = arranque::estado_inicial(
        &configuracion,
        Box::new(ServiciosReales::new(configuracion.clone())),
        Sistema::actual(),
        |nombre| std::env::var_os(nombre),
    );
    let viewport = egui::ViewportBuilder::default()
        .with_title(textos::TITULO)
        .with_inner_size(tema::TAMANO_VENTANA);
    // Un icono ilegible no impide abrir: la ventana sale sin él y el motivo queda en la consola.
    let viewport = match icono::decodificar(icono::ICONO_PNG) {
        Ok(imagen) => viewport.with_icon(imagen),
        Err(error) => {
            eprintln!("{}: {error}", textos::TITULO);
            viewport
        }
    };
    let opciones = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        textos::TITULO,
        opciones,
        Box::new(move |creacion| {
            tema::aplicar(&creacion.egui_ctx);
            let trabajador = Trabajador::arrancar(
                Box::new(MotorReal::new(configuracion, ajustes)),
                repintar(&creacion.egui_ctx),
            )?;
            let avisos = AvisosAlArrancar::arrancar(
                &ajustes_del_aviso,
                VERSION_INSTALADA,
                aviso_de_version::consulta_real,
                &aviso_de_version::registro_real(),
                || repintar(&creacion.egui_ctx),
            );
            Ok(Box::new(
                Ventana::new(aplicacion, trabajador, nucleo::plantillas::nucleo_comun())
                    .con_avisos(avisos),
            ))
        }),
    )?;
    Ok(())
}

/// Lo que pide a la ventana que se vuelva a pintar cuando llega un resultado de otro hilo.
fn repintar(contexto: &egui::Context) -> Avisar {
    let contexto = contexto.clone();
    Box::new(move || contexto.request_repaint())
}
