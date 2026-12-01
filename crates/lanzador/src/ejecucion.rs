//! Ejecución de un plan de lanzamiento ya decidido.

use std::process::Command;

use crate::{ErrorDeLanzamiento, PlanDeLanzamiento};

/// Véase [`crate::preparar`].
pub(crate) fn preparar(plan: &PlanDeLanzamiento) -> Result<(), ErrorDeLanzamiento> {
    for carpeta in &plan.carpetas_a_crear {
        std::fs::create_dir_all(carpeta).map_err(|origen| ErrorDeLanzamiento::Carpeta {
            carpeta: carpeta.clone(),
            origen,
        })?;
    }
    for (ruta, texto) in &plan.archivos_a_escribir {
        escribir(ruta, texto)?;
    }
    Ok(())
}

/// Véase [`crate::ejecutar`].
pub(crate) fn ejecutar(plan: &PlanDeLanzamiento) -> Result<(), ErrorDeLanzamiento> {
    preparar(plan)?;
    let (plan, sin_ventana) = sin_herencia_si_hace_falta(plan);
    let mut orden = Command::new(&plan.programa);
    orden
        .args(&plan.argumentos)
        .current_dir(&plan.carpeta)
        .envs(plan.variables.iter().map(|(nombre, valor)| (nombre, valor)));
    con_consola_nueva(&mut orden, sin_ventana);
    let mut hijo = orden
        .spawn()
        .map_err(|origen| ErrorDeLanzamiento::Proceso {
            programa: plan.programa.clone(),
            origen,
        })?;
    // Se recoge el proceso cuando termine, para que no quede como zombi; su resultado no importa,
    // porque la aplicación no espera a los agentes. Si wait falla, se ignora a propósito: este hilo
    // solo existe para recogerlo, nadie espera su respuesta y no hay ninguna acción posible.
    std::thread::spawn(move || {
        let _ = hijo.wait();
    });
    Ok(())
}

/// Escribe un archivo del plan, creando antes su carpeta.
fn escribir(ruta: &std::path::Path, texto: &str) -> Result<(), ErrorDeLanzamiento> {
    let error = |origen| ErrorDeLanzamiento::Carpeta {
        carpeta: ruta.to_path_buf(),
        origen,
    };
    if let Some(carpeta) = ruta.parent() {
        std::fs::create_dir_all(carpeta).map_err(error)?;
    }
    std::fs::write(ruta, texto).map_err(error)
}

/// En Windows, con alguna salida estándar redirigida, el plan que abre lo mismo con
/// `Start-Process` para que la terminal no la herede ([`crate::sin_herencia`]), y que el
/// intermedio va sin ventana. Si no hace falta o no se puede, el plan tal cual.
#[cfg(windows)]
fn sin_herencia_si_hace_falta(
    plan: &PlanDeLanzamiento,
) -> (std::borrow::Cow<'_, PlanDeLanzamiento>, bool) {
    use std::borrow::Cow;
    if !crate::sin_herencia::salidas_redirigidas() {
        return (Cow::Borrowed(plan), false);
    }
    match crate::sin_herencia::por_start_process(plan) {
        Some(intermedio) => (Cow::Owned(intermedio), true),
        None => (Cow::Borrowed(plan), false),
    }
}

/// En Linux la terminal la abre el emulador y no hereda nada que haya que evitar.
#[cfg(not(windows))]
fn sin_herencia_si_hace_falta(
    plan: &PlanDeLanzamiento,
) -> (std::borrow::Cow<'_, PlanDeLanzamiento>, bool) {
    (std::borrow::Cow::Borrowed(plan), false)
}

/// En Windows, el proceso se crea con una consola nueva y visible: todo lo que se abre es un
/// programa de consola que maneja el usuario (la terminal de PowerShell o Programator). El
/// PowerShell intermedio de [`crate::sin_herencia`] se crea sin ventana.
#[cfg(windows)]
fn con_consola_nueva(orden: &mut Command, sin_ventana: bool) {
    use std::os::windows::process::CommandExt;
    /// CREATE_NEW_CONSOLE, de la documentación de Process Creation Flags de Microsoft.
    const CONSOLA_NUEVA: u32 = 0x0000_0010;
    /// CREATE_NO_WINDOW, de la misma documentación.
    const SIN_VENTANA: u32 = 0x0800_0000;
    orden.creation_flags(if sin_ventana {
        SIN_VENTANA
    } else {
        CONSOLA_NUEVA
    });
}

/// En Linux no hay consola que crear: la ventana la abre el propio emulador de terminal.
#[cfg(not(windows))]
const fn con_consola_nueva(_orden: &mut Command, _sin_ventana: bool) {}
