//! Terminal que no hereda una salida redirigida, en Windows.
//!
//! Al crear un proceso, la biblioteca estándar de Rust le pasa la entrada y las salidas del padre.
//! Si Gestor Agentes se arrancó con la salida redirigida a un archivo, la terminal nueva escribiría
//! en ese archivo y no en su ventana. Para no heredarlas sin código unsafe, en ese caso la terminal
//! se abre a través de `Start-Process` de PowerShell, que crea el proceso con el shell de Windows
//! (ShellExecute) y le da su propia consola, sin los manejadores del padre: ver
//! https://learn.microsoft.com/powershell/module/microsoft.powershell.management/start-process
//! («-NoNewWindow ... Start a new process in the current console window. By default on Windows,
//! PowerShell opens a new window.», consultada el 2026-12-01). El PowerShell intermedio se crea
//! sin ventana y termina en cuanto la terminal está abierta.

use std::ffi::OsString;
use std::path::PathBuf;

use crate::base64::orden_codificada_powershell;
use crate::escapes::comilla_simple_powershell;
use crate::terminal::POWERSHELL;
use crate::PlanDeLanzamiento;

/// Opciones del PowerShell intermedio, antes de la orden codificada.
const OPCIONES_DEL_INTERMEDIO: [&str; 4] = [
    "-NoProfile",
    "-NonInteractive",
    "-ExecutionPolicy",
    "Bypass",
];
/// Opción de PowerShell para la orden codificada.
pub(crate) const ORDEN_CODIFICADA: &str = "-EncodedCommand";

/// El plan que abre lo mismo que `plan` a través de `Start-Process`, desde un PowerShell sin
/// ventana. Nada si algún argumento lleva espacios, comillas o está vacío: `Start-Process` en
/// Windows PowerShell 5.1 los une con espacios sin entrecomillarlos, y se cortarían. Los de la
/// terminal de los agentes (`-NoExit -EncodedCommand <Base64>`) nunca los llevan.
#[must_use]
pub fn por_start_process(plan: &PlanDeLanzamiento) -> Option<PlanDeLanzamiento> {
    let argumentos: Vec<&str> = plan
        .argumentos
        .iter()
        .map(|argumento| argumento.to_str().filter(|texto| es_simple(texto)))
        .collect::<Option<_>>()?;
    let programa = plan.programa.to_str()?;
    let carpeta = plan.carpeta.to_str()?;
    let lista: Vec<String> = argumentos
        .iter()
        .map(|argumento| format!("'{}'", comilla_simple_powershell(argumento)))
        .collect();
    let mut orden = format!(
        "Start-Process -FilePath '{}' -WorkingDirectory '{}'",
        comilla_simple_powershell(programa),
        comilla_simple_powershell(carpeta)
    );
    if !lista.is_empty() {
        orden.push_str(&format!(" -ArgumentList {}", lista.join(",")));
    }
    let mut argumentos_del_intermedio: Vec<OsString> =
        OPCIONES_DEL_INTERMEDIO.iter().map(OsString::from).collect();
    argumentos_del_intermedio.push(OsString::from(ORDEN_CODIFICADA));
    argumentos_del_intermedio.push(OsString::from(orden_codificada_powershell(&orden)));
    Some(PlanDeLanzamiento {
        programa: PathBuf::from(POWERSHELL),
        argumentos: argumentos_del_intermedio,
        ..plan.clone()
    })
}

/// Si un argumento pasa intacto por `-ArgumentList`: no vacío, sin espacios ni comillas.
fn es_simple(texto: &str) -> bool {
    !texto.is_empty()
        && !texto
            .chars()
            .any(|c| c.is_whitespace() || c == '"' || c == '\'')
}

/// Si alguna de las tres salidas estándar del proceso está redirigida: tiene manejador y no es
/// una consola. Una aplicación de ventana arrancada desde el Explorador no tiene ninguno.
#[cfg(windows)]
#[must_use]
pub fn salidas_redirigidas() -> bool {
    use std::io::IsTerminal;
    use std::os::windows::io::AsRawHandle;
    let redirigida = |manejador: std::os::windows::io::RawHandle, terminal: bool| {
        !manejador.is_null() && !terminal
    };
    redirigida(
        std::io::stdin().as_raw_handle(),
        std::io::stdin().is_terminal(),
    ) || redirigida(
        std::io::stdout().as_raw_handle(),
        std::io::stdout().is_terminal(),
    ) || redirigida(
        std::io::stderr().as_raw_handle(),
        std::io::stderr().is_terminal(),
    )
}
