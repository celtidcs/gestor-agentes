//! Guiones y órdenes de la terminal en la que se abren Claude, codex, agy y, en Linux,
//! Programator.
//!
//! Traducción de las terminales de PowerShell y de Linux del lanzador de la 2.3.2. Sin
//! argumentos, el texto que se genera es el mismo, carácter
//! a carácter; cada argumento se añade tras el programa, escapado igual que las demás cadenas.

use std::ffi::OsString;

use canal::contrato;
use canal::contrato::opciones_del_vigilante as op;

use crate::base64::orden_codificada_powershell;
use crate::escapes::{comilla_simple_bash, comilla_simple_powershell};

/// Programa de la terminal de Windows.
pub(crate) const POWERSHELL: &str = "powershell.exe";

/// Cada cuántos milisegundos restaura el guion de PowerShell el título de la ventana. Las
/// interfaces de terminal de los agentes lo cambian al arrancar y mientras trabajan; un segundo es
/// lo que usaba la 2.3.2, lo bastante corto para que el
/// título vuelva enseguida y lo bastante largo para no cargar la consola.
const INTERVALO_DE_RESTAURACION_DEL_TITULO_MS: u32 = 1000;

/// Clase de C# que restaura el título desde un hilo del sistema. Un bloque de PowerShell como
/// TimerCallback no sirve: corre en un hilo sin entorno de PowerShell y tumba powershell.exe con
/// PSInvalidOperation en ScriptBlock.GetContextFromTLS (evento 1001 de Windows Error Reporting,
/// visto 40 veces entre el 2026-11-19 y el 2026-11-22, dos segundos después de abrir cada
/// terminal). El agente seguía vivo porque la consola sobrevive, pero la terminal no.
const CLASE_DEL_TITULO: &str = "GestorAgentesTitulo";

/// Emuladores de terminal de Linux, por orden de preferencia: GNOME, KDE, XFCE y X11 genérico.
/// xterm es el último recurso, porque está en casi cualquier sistema con X11.
pub(crate) const TERMINALES_LINUX: [TerminalLinux; 4] = [
    TerminalLinux::Gnome,
    TerminalLinux::Konsole,
    TerminalLinux::Xfce,
    TerminalLinux::Xterm,
];

/// Emulador de terminal de Linux.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TerminalLinux {
    /// gnome-terminal.
    Gnome,
    /// konsole.
    Konsole,
    /// xfce4-terminal.
    Xfce,
    /// xterm.
    Xterm,
}

impl TerminalLinux {
    /// Nombre del programa.
    pub(crate) const fn programa(self) -> &'static str {
        match self {
            Self::Gnome => "gnome-terminal",
            Self::Konsole => "konsole",
            Self::Xfce => "xfce4-terminal",
            Self::Xterm => "xterm",
        }
    }

    /// Argumentos que abren `guion` con bash en una ventana titulada `titulo`.
    ///
    /// Cada dato va en su propio argumento. En xfce4-terminal se usa -x y no -e, porque -e vuelve
    /// a interpretar su texto como una orden.
    pub(crate) fn argumentos(self, titulo: &str, guion: &str) -> Vec<OsString> {
        let textos: Vec<String> = match self {
            Self::Gnome => vec![format!("--title={titulo}"), "--".into()],
            Self::Konsole => vec!["--title".into(), titulo.into(), "-e".into()],
            Self::Xfce => vec![format!("--title={titulo}"), "-x".into()],
            Self::Xterm => vec!["-T".into(), titulo.into(), "-e".into()],
        };
        textos
            .into_iter()
            .chain(["bash".into(), "-c".into(), guion.into()])
            .map(OsString::from)
            .collect()
    }
}

/// Separador de carpetas de PowerShell en Windows.
const SEPARADOR_DE_WINDOWS: char = '\\';

/// Extensión de los ejecutables de Windows.
const EXTENSION_DE_WINDOWS: &str = ".exe";

/// Vigilante del canal dentro del proyecto, relativo a su carpeta, para PowerShell. Lo copia ahí
/// Gestor Agentes (nucleo::proyecto::vigilante).
fn vigilante_powershell() -> String {
    contrato::ruta_relativa_del_vigilante(SEPARADOR_DE_WINDOWS, EXTENSION_DE_WINDOWS)
}

/// El mismo vigilante, para bash.
fn vigilante_bash() -> String {
    contrato::ruta_relativa_del_vigilante('/', "")
}

/// Opciones del vigilante persistente de Codex que lanza la terminal antes de abrirlo. La terminal
/// añade su propio número de proceso tras ellas, y la identidad le llega en GESTOR_AGENTE.
fn opciones_del_vigilante_de_codex() -> String {
    [
        op::PERSISTENTE,
        op::ENTREGA,
        op::ENTREGA_CODEX,
        op::DESDE_TERMINAL,
    ]
    .join(" ")
}

/// Línea de PowerShell que, si el proyecto tiene el vigilante, lo deja en segundo plano y oculto
/// vigilando para la sesión de Codex que se abre a continuación en esta terminal. Va fuera del
/// sandbox de Codex, que no le deja ver los procesos.
fn vigilante_de_codex_powershell() -> String {
    let vigilante = vigilante_powershell();
    let opciones = opciones_del_vigilante_de_codex();
    format!(
        "if (Test-Path -LiteralPath '{vigilante}') {{ Start-Process -FilePath '{vigilante}' -ArgumentList \"{opciones} $PID\" -WindowStyle Hidden }}"
    )
}

/// Lo mismo en bash, con la salida descartada para no ensuciar la terminal.
fn vigilante_de_codex_bash() -> String {
    let vigilante = vigilante_bash();
    let opciones = opciones_del_vigilante_de_codex();
    format!("if [ -x '{vigilante}' ]; then '{vigilante}' {opciones} $$ >/dev/null 2>&1 & fi; ")
}

/// Orden de PowerShell que enseña un aviso en la terminal.
fn aviso_powershell(aviso: &str) -> String {
    format!("Write-Warning '{}'", comilla_simple_powershell(aviso))
}

/// Orden de bash que enseña un aviso en la terminal, por la salida de errores.
fn aviso_bash(aviso: &str) -> String {
    format!("printf '%s\\n' '{}' >&2; ", comilla_simple_bash(aviso))
}

/// Variable de entorno que se fija dentro del guion de la terminal.
pub(crate) struct Asignacion<'a> {
    /// Nombre de la variable; lo fija el programa, nunca el usuario.
    pub(crate) nombre: &'a str,
    /// Valor, que se escapa.
    pub(crate) valor: &'a str,
}

/// Lo que la terminal lanza antes del agente.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PrevioDeTerminal {
    /// Nada.
    Ninguno,
    /// El vigilante persistente de Codex, oculto y en segundo plano, y después el aviso, si lo hay.
    VigilanteDeCodex {
        /// Aviso para el usuario antes de abrir Codex.
        aviso: Option<&'static str>,
    },
    /// Un aviso para el usuario, en la terminal, antes de abrir el agente.
    Aviso(&'static str),
}

/// Guion de PowerShell que fija el título (y lo restaura cada segundo con un temporizador, porque
/// las interfaces de terminal de los agentes lo cambian), quita las variables `quitadas`, asigna
/// las demás, entra en la carpeta, lanza lo que pida `previo` y ejecuta el programa con sus
/// argumentos.
pub(crate) fn guion_powershell(
    titulo: &str,
    variables: &[Asignacion<'_>],
    quitadas: &[&str],
    carpeta: &str,
    ejecutable: &str,
    argumentos: &[&str],
    previo: PrevioDeTerminal,
) -> String {
    let mut partes = vec![
        format!("$t = '{}'", comilla_simple_powershell(titulo)),
        "[Console]::Title = $t".to_owned(),
        format!(
            "Add-Type -TypeDefinition 'public static class {CLASE_DEL_TITULO} {{ \
             static System.Threading.Timer reloj; \
             public static void Fijar(string titulo) {{ reloj = new System.Threading.Timer(estado => System.Console.Title = titulo, null, 0, {INTERVALO_DE_RESTAURACION_DEL_TITULO_MS}); }} \
             public static void Parar() {{ if (reloj != null) {{ reloj.Dispose(); }} }} }}'"
        ),
        format!("[{CLASE_DEL_TITULO}]::Fijar($t)"),
    ];
    partes.extend(quitadas.iter().map(|nombre| {
        format!("Remove-Item -LiteralPath 'Env:{nombre}' -ErrorAction SilentlyContinue")
    }));
    partes.extend(variables.iter().map(|v| {
        format!(
            "$env:{} = '{}'",
            v.nombre,
            comilla_simple_powershell(v.valor)
        )
    }));
    partes.push(format!(
        "Set-Location -LiteralPath '{}'",
        comilla_simple_powershell(carpeta)
    ));
    match previo {
        PrevioDeTerminal::VigilanteDeCodex { aviso } => {
            partes.push(vigilante_de_codex_powershell());
            partes.extend(aviso.map(aviso_powershell));
        }
        PrevioDeTerminal::Aviso(aviso) => partes.push(aviso_powershell(aviso)),
        PrevioDeTerminal::Ninguno => {}
    }
    let mut llamada = format!("& '{}'", comilla_simple_powershell(ejecutable));
    for argumento in argumentos {
        anadir_entre_comillas(&mut llamada, " ", &comilla_simple_powershell(argumento), "");
    }
    partes.push(llamada);
    partes.push(format!("[{CLASE_DEL_TITULO}]::Parar()"));
    partes.push("[Console]::Title = $t".to_owned());
    partes.join("; ")
}

/// Argumentos de powershell.exe que ejecutan `guion` sin cerrar la ventana al terminar.
pub(crate) fn argumentos_powershell(guion: &str) -> Vec<OsString> {
    vec![
        OsString::from("-NoExit"),
        OsString::from(crate::sin_herencia::ORDEN_CODIFICADA),
        OsString::from(orden_codificada_powershell(guion)),
    ]
}

/// Guion de bash que quita las variables `quitadas`, exporta las demás, entra en la carpeta,
/// lanza lo que pida `previo`,
/// ejecuta el programa con sus argumentos y, al terminar, deja abierta
/// la ventana con `exec bash` (como -NoExit en PowerShell).
pub(crate) fn guion_bash(
    variables: &[Asignacion<'_>],
    quitadas: &[&str],
    carpeta: &str,
    ejecutable: &str,
    argumentos: &[&str],
    previo: PrevioDeTerminal,
) -> String {
    let mut guion: String = quitadas
        .iter()
        .map(|nombre| format!("unset {nombre}; "))
        .chain(
            variables
                .iter()
                .map(|v| format!("export {}='{}'; ", v.nombre, comilla_simple_bash(v.valor))),
        )
        .collect();
    anadir_entre_comillas(&mut guion, "cd ", &comilla_simple_bash(carpeta), "; ");
    match previo {
        PrevioDeTerminal::VigilanteDeCodex { aviso } => {
            guion.push_str(&vigilante_de_codex_bash());
            if let Some(aviso) = aviso {
                guion.push_str(&aviso_bash(aviso));
            }
        }
        PrevioDeTerminal::Aviso(aviso) => guion.push_str(&aviso_bash(aviso)),
        PrevioDeTerminal::Ninguno => {}
    }
    anadir_entre_comillas(&mut guion, "", &comilla_simple_bash(ejecutable), "");
    for argumento in argumentos {
        anadir_entre_comillas(&mut guion, " ", &comilla_simple_bash(argumento), "");
    }
    guion.push_str("; ");
    guion.push_str("exec bash");
    guion
}

/// Añade a `destino` el texto `antes`, después `escapado` entre comillas simples y por último
/// `despues`. `escapado` ya tiene que venir escapado para el intérprete al que va el guion.
fn anadir_entre_comillas(destino: &mut String, antes: &str, escapado: &str, despues: &str) {
    destino.push_str(antes);
    destino.push('\'');
    destino.push_str(escapado);
    destino.push('\'');
    destino.push_str(despues);
}
