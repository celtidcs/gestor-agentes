//! Decisión pura de cómo se abre cada herramienta.
//!
//! Traducción del lanzador de la 2.3.2 y sus búsquedas de ejecutables, más Programator, con
//! codex y agy en terminal y sin aplicaciones de escritorio desde la 3.0.0. Nada de aquí toca el sistema: todo pasa por [`EntornoDelSistema`].

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::npm;
use crate::terminal::{self, Asignacion, PrevioDeTerminal, TERMINALES_LINUX};
use crate::textos;
use crate::toml::cadena_toml;
use crate::{
    AjusteDeEntorno, EntornoDelSistema, ErrorDeLanzamiento, Herramienta, PeticionDeLanzamiento,
    PlanDeLanzamiento, Sistema, VARIABLE_IDENTIDAD, VARIABLE_PROYECTO,
};

/// Nombre del ejecutable de Claude Code, sin extensión.
const NOMBRE_CLAUDE: &str = "claude";
/// Nombre del ejecutable de Codex CLI, sin extensión.
const NOMBRE_CODEX: &str = "codex";
/// Extensiones de Claude en Windows, por orden: npm instala Claude Code con un lanzador .cmd.
const EXTENSIONES_CLAUDE_WINDOWS: [&str; 2] = [".exe", ".cmd"];
/// Extensiones de Codex CLI en Windows, por orden. Se acepta .cmd (npm instala codex con un
/// lanzador .cmd); al abrirlo, [`npm::programa_directo`] lo cambia por node y su guion, para que
/// cmd.exe no reinterprete los argumentos, que llevan la ruta del proyecto.
const EXTENSIONES_CODEX_WINDOWS: [&str; 2] = [".exe", ".cmd"];
/// Nombre del ejecutable de agy, la CLI de Antigravity, sin extensión.
const NOMBRE_AGY: &str = "agy";
/// Extensiones de agy en Windows: su instalador oficial deja un agy.exe.
const EXTENSIONES_AGY_WINDOWS: [&str; 1] = [".exe"];
/// Carpetas bajo %LOCALAPPDATA% donde el instalador oficial de agy deja su programa en Windows
/// (https://antigravity.google/docs/getting-started?tab=cli; comprobado con agy 1.5.5 en
/// Windows).
const CARPETAS_AGY_WINDOWS: [&str; 2] = ["agy", "bin"];
/// Carpetas bajo %LOCALAPPDATA% donde el instalador oficial de Codex CLI deja codex.exe en
/// Windows: «$defaultVisibleBinDir = Join-Path $env:LOCALAPPDATA "Programs\OpenAI\Codex\bin"»
/// (https://releases.openai.com/codex/install.ps1, leído al escribir esto). El instalador también la
/// añade al PATH del usuario, pero un programa abierto antes de instalar no lo ve, y así se
/// encuentra igual.
const CARPETAS_CODEX_WINDOWS: [&str; 4] = ["Programs", "OpenAI", "Codex", "bin"];
/// Carpetas del sistema donde se busca un ejecutable en Linux después de ~/.local/bin.
const CARPETAS_SISTEMA_LINUX: [&str; 2] = ["/usr/local/bin", "/usr/bin"];
/// Separador entre la identidad y el proyecto en el título de la terminal, como en la 2.3.2.
const SEPARADOR_TITULO: &str = " · ";
/// Variable que, vacía, evita que Claude Code se crea anidado si la app se abrió desde una
/// sesión suya.
const VARIABLE_CLAUDECODE: &str = "CLAUDECODE";
/// Variable que, a 1, impide que Claude Code pare sus tareas de fondo inactivas cuando falta
/// memoria. Tiene que estar en el entorno con que arranca: ponerla desde dentro de la sesión no
/// sirve. La documentación oficial de Claude Code no la recoge; consta en el aviso que da el
/// propio Claude Code al pararlas y en https://github.com/anthropics/claude-code/issues/71459.
const VARIABLE_TAREAS_DE_FONDO_CLAUDE: &str = "CLAUDE_CODE_DISABLE_BG_SHELL_PRESSURE_REAP";
/// Valor que activa esa protección.
const VALOR_TAREAS_DE_FONDO_PROTEGIDAS: &str = "1";
/// Opción con la que Programator recibe la carpeta del proyecto.
const OPCION_RUTA_PROGRAMATOR: &str = "--ruta";
/// Opción de agy que abre la sesión interactiva con un primer mensaje: «-i Short alias for
/// --prompt-interactive», «Run an initial prompt interactively and continue the session»
/// (agy --help, comprobado el 2026-11-13). Claude Code y codex
/// reciben el mensaje como argumento posicional: «claude "query"», «Start interactive session
/// with initial prompt» (https://code.claude.com/docs/en/cli-reference) y «Usage: codex
/// [OPTIONS] [PROMPT]» (codex --help, el mismo día).
const OPCION_MENSAJE_AGY: &str = "-i";

/// Permisos con que se abre Codex si el perfil no fija otros ([`permisos_de_codex`]): sandbox de
/// escritura en el proyecto, con red, y sin pedir nunca aprobación. Valores de
/// https://learn.chatgpt.com/docs/agent-approvals-security («--ask-for-approval never» y
/// `sandbox_workspace_write.network_access`, que workspace-write deja apagada si no se activa).
/// La red hace falta para que el agente pueda usar máquinas de pruebas o descargar dependencias.
/// Los agentes trabajan de forma autónoma, sin pedir permiso para cada tarea.
const PERMISOS_DE_CODEX: [&str; 6] = [
    "-s",
    "workspace-write",
    "-a",
    "never",
    "-c",
    "sandbox_workspace_write.network_access=true",
];

/// En Windows, preferir MXC, el sandbox que OpenAI recomienda allí: «[features] prefer_mxc =
/// true» (https://learn.chatgpt.com/docs/windows/windows-sandbox). Si el equipo no lo admite,
/// Codex usa su modo de respaldo; `windows.sandbox="mxc"` en cambio falla en ese caso.
const PREFERIR_MXC: [&str; 2] = ["-c", "features.prefer_mxc=true"];

/// Claves de configuración de Codex que fijan sus permisos. Un perfil que pase cualquiera con
/// `-c` decide él los permisos y Gestor no añade los suyos.
const CLAVES_DE_PERMISOS_DE_CODEX: [&str; 5] = [
    "approval_policy",
    "sandbox_mode",
    "sandbox_workspace_write",
    "features.prefer_mxc",
    "windows.sandbox",
];

/// Opciones de Codex con que un perfil fija su sandbox o su aprobación (`codex --help`, 0.167.1).
const OPCIONES_DE_PERMISOS_DE_CODEX: [&str; 6] = [
    "-s",
    "--sandbox",
    "-a",
    "--ask-for-approval",
    "--approve-for-me",
    "--dangerously-bypass-approvals-and-sandbox",
];

/// En Windows, abrir los shells de las órdenes de Codex sin login, es decir, sin el perfil de
/// PowerShell del usuario. Dentro del entorno aislado de Codex ese perfil no se puede cargar
/// («Error en la comprobación de AuthorizationManager» en cada orden) y, sin login, el error
/// desaparece (comprobado con Codex CLI 0.171.0 en Windows 11 el 2026-12-01). La clave es
/// `allow_login_shell` de https://developers.openai.com/codex/config-reference.
const SIN_LOGIN_EN_WINDOWS: [&str; 2] = ["-c", "allow_login_shell=false"];

/// Clave de configuración de Codex que decide si sus órdenes usan un shell con login. Si el
/// perfil la pasa con `-c`, manda el perfil y Gestor no añade [`SIN_LOGIN_EN_WINDOWS`].
const CLAVE_DEL_SHELL_CON_LOGIN: &str = "allow_login_shell";

/// Ruta del socket del servicio de fondo de Codex dentro de la carpeta de su cuenta: el
/// `socketPath` que da `codex app-server daemon version` (Codex CLI 0.171.0, 2026-12-01) es
/// `<CODEX_HOME>/app-server-control/app-server-control.sock`.
const SOCKET_DEL_SERVICIO_CODEX: [&str; 2] = ["app-server-control", "app-server-control.sock"];

/// Bytes que puede medir la ruta de un socket de Unix sin contar el nulo final: `sun_path` tiene
/// 108 bytes (UNIX_PATH_MAX en afunix.h de Windows; unix(7) en Linux) y la ruta tiene que ser
/// más corta. Con una ruta de 113 bytes, Codex no conecta con su servicio («path must be shorter
/// than SUN_LEN»); con una de 89, sí (Codex CLI 0.171.0 en Windows 11, 2026-12-01).
const MAXIMO_DE_LA_RUTA_DEL_SOCKET: usize = 107;

/// Opción de Codex que fija una clave de configuración solo para esta sesión: «Use `-c` /
/// `--config` when you need to override an arbitrary key» (https://learn.chatgpt.com/docs/config-file/config-advanced).
const OPCION_CONFIGURACION_CODEX: &str = "-c";

/// Clave de Codex con las variables que fija en cada orden que ejecuta: «`shell_environment_policy`
/// controls which environment variables Codex passes to spawned commands», y `set` se aplica
/// después de las exclusiones (https://learn.chatgpt.com/docs/config-file/config-advanced).
///
/// Hace falta porque Codex CLI ejecuta las órdenes en un servicio de fondo que comparten todas
/// sus sesiones del equipo: el shell de una orden es hijo de ese servicio, no de la terminal que
/// abrió Gestor, y hereda las variables de la sesión que lo arrancó, que puede ser de otro
/// proyecto (comprobado con Codex CLI 0.167.1 en Windows el 2026-11-19).
const CLAVE_VARIABLES_DE_ORDENES_CODEX: &str = "shell_environment_policy.set";

/// Opción de agy que fija su proyecto por id o nombre (`agy --help`, versión 1.5.12). Sin ella
/// abre su proyecto por defecto.
const OPCION_PROYECTO_AGY: &str = "--project";

/// Opción de agy que crea un proyecto para la sesión en la carpeta donde se abre: «Create a new
/// project for this session» (ayuda de agy 1.5.14, `agy --help`). Lo crea con esa carpeta: visto
/// en ~/.gemini/config/projects/ el 2026-11-22.
const OPCION_PROYECTO_NUEVO_AGY: &str = "--new-project";

/// Véase [`crate::planificar`].
pub(crate) fn planificar(
    peticion: &PeticionDeLanzamiento,
    sistema: Sistema,
    entorno: &dyn EntornoDelSistema,
) -> Result<PlanDeLanzamiento, ErrorDeLanzamiento> {
    match peticion.herramienta {
        Herramienta::Claude => plan_de_claude(peticion, sistema, entorno),
        Herramienta::Codex => plan_de_codex(peticion, sistema, entorno),
        Herramienta::Gemini => plan_de_gemini(peticion, sistema, entorno),
        Herramienta::Programator => plan_de_programator(peticion, sistema, entorno),
    }
}

/// Véase [`crate::detectar_ejecutable`].
pub(crate) fn detectar_ejecutable(
    herramienta: Herramienta,
    ruta_fijada: Option<&Path>,
    sistema: Sistema,
    entorno: &dyn EntornoDelSistema,
) -> Option<PathBuf> {
    if let Some(ruta) = ruta_fijada {
        return entorno.existe(ruta).then(|| ruta.to_path_buf());
    }
    match herramienta {
        Herramienta::Claude => {
            buscar_ejecutable(NOMBRE_CLAUDE, &EXTENSIONES_CLAUDE_WINDOWS, sistema, entorno)
        }
        Herramienta::Codex => buscar_con_instalador(
            &ProgramaConInstalador {
                nombre: NOMBRE_CODEX,
                extensiones_windows: &EXTENSIONES_CODEX_WINDOWS,
                carpetas_del_instalador: &CARPETAS_CODEX_WINDOWS,
            },
            sistema,
            entorno,
        ),
        Herramienta::Gemini => buscar_con_instalador(
            &ProgramaConInstalador {
                nombre: NOMBRE_AGY,
                extensiones_windows: &EXTENSIONES_AGY_WINDOWS,
                carpetas_del_instalador: &CARPETAS_AGY_WINDOWS,
            },
            sistema,
            entorno,
        ),
        Herramienta::Programator => None,
    }
}

/// El ejecutable que abre la petición, con la misma búsqueda que [`detectar_ejecutable`], o el
/// error que explica por qué no lo hay.
fn ejecutable_de(
    peticion: &PeticionDeLanzamiento,
    sistema: Sistema,
    entorno: &dyn EntornoDelSistema,
) -> Result<PathBuf, ErrorDeLanzamiento> {
    detectar_ejecutable(
        peticion.herramienta,
        peticion.ejecutable.as_deref(),
        sistema,
        entorno,
    )
    .ok_or_else(|| sin_ejecutable(peticion, sistema))
}

/// Error cuando no hay ejecutable: el perfil de Programator sin ruta está incompleto; una ruta
/// fijada que no existe se nombra en el mensaje; y si no se encuentra el programa, se dice dónde
/// se ha buscado.
fn sin_ejecutable(peticion: &PeticionDeLanzamiento, sistema: Sistema) -> ErrorDeLanzamiento {
    let herramienta = textos::nombre(peticion.herramienta).to_owned();
    match &peticion.ejecutable {
        Some(fijado) => ErrorDeLanzamiento::NoEncontrada {
            herramienta,
            detalle: textos::ejecutable_inexistente(fijado),
        },
        None if peticion.herramienta == Herramienta::Programator => {
            ErrorDeLanzamiento::PerfilIncompleto {
                identidad: peticion.identidad.clone(),
                detalle: textos::PROGRAMATOR_SIN_EJECUTABLE.to_owned(),
            }
        }
        None => ErrorDeLanzamiento::NoEncontrada {
            herramienta,
            detalle: textos::donde_se_busco(peticion.herramienta, sistema).to_owned(),
        },
    }
}

/// Lo que se abre en una terminal: título de la ventana, variables, carpeta de trabajo, programa,
/// argumentos y carpetas que hay que crear antes.
struct OrdenDeTerminal<'a> {
    titulo: String,
    variables: Vec<Asignacion<'a>>,
    /// Variables que la terminal quita antes de asignar las demás.
    quitadas: Vec<&'static str>,
    carpeta: &'a Path,
    programa: &'a Path,
    argumentos: Vec<&'a str>,
    carpetas_a_crear: Vec<PathBuf>,
    /// Archivos que se escriben antes, como la anotación de los proyectos de agy.
    archivos_a_escribir: Vec<(PathBuf, String)>,
    /// Lo que la terminal lanza antes: el vigilante persistente de Codex en su plan, o un aviso.
    previo: PrevioDeTerminal,
}

/// Plan que abre una orden en una terminal: PowerShell en Windows y el primer emulador
/// disponible en Linux. Las rutas se escriben en el guion, así que tienen que ser Unicode.
fn plan_en_terminal(
    orden: OrdenDeTerminal<'_>,
    sistema: Sistema,
    entorno: &dyn EntornoDelSistema,
) -> Result<PlanDeLanzamiento, ErrorDeLanzamiento> {
    let carpeta = como_texto(orden.carpeta)?;
    let programa = como_texto(orden.programa)?;
    let (programa_terminal, argumentos) = match sistema {
        Sistema::Windows => {
            let guion = terminal::guion_powershell(
                &orden.titulo,
                &orden.variables,
                &orden.quitadas,
                carpeta,
                programa,
                &orden.argumentos,
                orden.previo,
            );
            (
                PathBuf::from(terminal::POWERSHELL),
                terminal::argumentos_powershell(&guion),
            )
        }
        Sistema::Linux => {
            let guion = terminal::guion_bash(
                &orden.variables,
                &orden.quitadas,
                carpeta,
                programa,
                &orden.argumentos,
                orden.previo,
            );
            let emulador = TERMINALES_LINUX
                .iter()
                .copied()
                .find(|t| entorno.buscar_en_path(t.programa(), &[]).is_some())
                .unwrap_or(terminal::TerminalLinux::Xterm);
            (
                PathBuf::from(emulador.programa()),
                emulador.argumentos(&orden.titulo, &guion),
            )
        }
    };
    Ok(PlanDeLanzamiento {
        programa: programa_terminal,
        argumentos,
        variables: Vec::new(),
        carpeta: orden.carpeta.to_path_buf(),
        carpetas_a_crear: orden.carpetas_a_crear,
        archivos_a_escribir: orden.archivos_a_escribir,
    })
}

/// Título de la ventana de terminal: «<identidad> · <proyecto>», como en la 2.3.2.
fn titulo(peticion: &PeticionDeLanzamiento) -> String {
    format!(
        "{}{SEPARADOR_TITULO}{}",
        peticion.identidad, peticion.nombre_proyecto
    )
}

/// La asignación de GESTOR_AGENTE para el guion de la terminal.
fn asignacion_de_identidad(peticion: &PeticionDeLanzamiento) -> Asignacion<'_> {
    Asignacion {
        nombre: VARIABLE_IDENTIDAD,
        valor: peticion.identidad.as_str(),
    }
}

/// La asignación de GESTOR_PROYECTO, con la carpeta del proyecto, o el error si su ruta no es
/// Unicode válido.
fn asignacion_de_proyecto(
    peticion: &PeticionDeLanzamiento,
) -> Result<Asignacion<'_>, ErrorDeLanzamiento> {
    Ok(Asignacion {
        nombre: VARIABLE_PROYECTO,
        valor: como_texto(&peticion.carpeta_proyecto)?,
    })
}

/// Claude Code en una terminal: PowerShell en Windows y el primer emulador disponible en Linux.
/// Si el programa no se encuentra, es un error. La 2.3.2 confiaba entonces en que el intérprete
/// lo encontrase por su nombre, pero desde la 3.0.0 la detección y el lanzamiento usan la misma
/// búsqueda, y un botón solo se muestra si esa búsqueda encuentra el programa.
fn plan_de_claude(
    peticion: &PeticionDeLanzamiento,
    sistema: Sistema,
    entorno: &dyn EntornoDelSistema,
) -> Result<PlanDeLanzamiento, ErrorDeLanzamiento> {
    let programa =
        npm::programa_directo(ejecutable_de(peticion, sistema, entorno)?, sistema, entorno);
    let cuenta = cambio_de_cuenta(peticion)?;
    let mut variables = vec![
        asignacion_de_identidad(peticion),
        asignacion_de_proyecto(peticion)?,
        Asignacion {
            nombre: VARIABLE_CLAUDECODE,
            valor: "",
        },
    ];
    variables.extend(proteccion_de_tareas_de_fondo(peticion));
    variables.extend(cuenta.poner);
    plan_en_terminal(
        OrdenDeTerminal {
            titulo: titulo(peticion),
            variables,
            quitadas: cuenta.quitar.into_iter().collect(),
            carpeta: &peticion.carpeta_proyecto,
            programa: &programa.ruta,
            argumentos: programa
                .guion
                .as_deref()
                .into_iter()
                .chain(mensaje_inicial(peticion))
                .collect(),
            carpetas_a_crear: cuenta.carpeta_a_crear.into_iter().collect(),
            archivos_a_escribir: Vec::new(),
            previo: PrevioDeTerminal::Ninguno,
        },
        sistema,
        entorno,
    )
}

/// La variable que protege las tareas de fondo de Claude Code, si el perfil lo pide (ver
/// [`PeticionDeLanzamiento::proteger_tareas_de_fondo`]).
fn proteccion_de_tareas_de_fondo(peticion: &PeticionDeLanzamiento) -> Option<Asignacion<'static>> {
    peticion.proteger_tareas_de_fondo.then_some(Asignacion {
        nombre: VARIABLE_TAREAS_DE_FONDO_CLAUDE,
        valor: VALOR_TAREAS_DE_FONDO_PROTEGIDAS,
    })
}

/// Lo que el ajuste de entorno de la cuenta cambia en la terminal: la variable que pone (con la
/// carpeta de la cuenta, que se crea si falta) o la que quita.
#[derive(Default)]
struct CambioDeCuenta<'a> {
    poner: Option<Asignacion<'a>>,
    quitar: Option<&'static str>,
    carpeta_a_crear: Option<PathBuf>,
}

/// Traduce el ajuste de entorno de la petición (ver [`PeticionDeLanzamiento::ajuste_de_entorno`])
/// a la terminal. Devuelve el error si la carpeta no es Unicode válido.
///
/// Desviación de la norma de integración de deteccion-agentes (N8): el ajuste no se aplica con `AjusteDeEntorno::aplicar_a` sobre un `Command`,
/// porque el agente no es hijo de Gestor sino de la terminal que este abre. Se escribe en el
/// guion de esa terminal, que quita la variable (`Remove-Item Env:` o `unset`) o la pone.
fn cambio_de_cuenta(
    peticion: &PeticionDeLanzamiento,
) -> Result<CambioDeCuenta<'_>, ErrorDeLanzamiento> {
    Ok(match &peticion.ajuste_de_entorno {
        None => CambioDeCuenta::default(),
        Some(AjusteDeEntorno::Poner { variable, valor }) => CambioDeCuenta {
            poner: Some(Asignacion {
                nombre: variable,
                valor: como_texto(valor)?,
            }),
            quitar: None,
            carpeta_a_crear: Some(valor.clone()),
        },
        Some(AjusteDeEntorno::Quitar { variable }) => CambioDeCuenta {
            quitar: Some(variable),
            ..CambioDeCuenta::default()
        },
    })
}

/// Una ruta como texto para el guion de la terminal, o el error si no es Unicode válido.
fn como_texto(ruta: &Path) -> Result<&str, ErrorDeLanzamiento> {
    ruta.to_str()
        .ok_or_else(|| ErrorDeLanzamiento::RutaNoUnicode {
            ruta: ruta.to_path_buf(),
        })
}

/// Codex CLI en una terminal, en la carpeta del proyecto, con GESTOR_AGENTE y GESTOR_PROYECTO en
/// la terminal y en las órdenes de la sesión ([`variables_de_ordenes_codex`]), el ajuste de
/// CODEX_HOME de la cuenta ([`cambio_de_cuenta`]) y los argumentos del perfil.
fn plan_de_codex(
    peticion: &PeticionDeLanzamiento,
    sistema: Sistema,
    entorno: &dyn EntornoDelSistema,
) -> Result<PlanDeLanzamiento, ErrorDeLanzamiento> {
    let programa =
        npm::programa_directo(ejecutable_de(peticion, sistema, entorno)?, sistema, entorno);
    let variables_de_ordenes = variables_de_ordenes_codex(peticion)?;
    let cuenta = cambio_de_cuenta(peticion)?;
    let mut variables = vec![
        asignacion_de_identidad(peticion),
        asignacion_de_proyecto(peticion)?,
    ];
    variables.extend(cuenta.poner);
    plan_en_terminal(
        OrdenDeTerminal {
            titulo: titulo(peticion),
            variables,
            quitadas: cuenta.quitar.into_iter().collect(),
            carpeta: &peticion.carpeta_proyecto,
            programa: &programa.ruta,
            argumentos: programa
                .guion
                .as_deref()
                .into_iter()
                .chain(variables_de_ordenes.iter().map(String::as_str))
                .chain(argumentos_del_perfil(peticion))
                .chain(permisos_de_codex(peticion, sistema))
                .chain(sin_login_de_codex(peticion, sistema))
                .chain(mensaje_inicial(peticion))
                .collect(),
            carpetas_a_crear: cuenta.carpeta_a_crear.into_iter().collect(),
            archivos_a_escribir: Vec::new(),
            previo: PrevioDeTerminal::VigilanteDeCodex {
                aviso: carpeta_de_la_cuenta_codex(peticion, entorno)
                    .filter(|carpeta| socket_demasiado_largo(carpeta))
                    .map(|_| textos::AVISO_DE_CUENTA_CODEX_CON_RUTA_LARGA),
            },
        },
        sistema,
        entorno,
    )
}

/// En Windows, [`SIN_LOGIN_EN_WINDOWS`], salvo que el perfil fije él
/// [`CLAVE_DEL_SHELL_CON_LOGIN`] con `-c`. En Linux, nada: allí el perfil del shell carga y puede
/// poner el PATH que necesitan las órdenes.
fn sin_login_de_codex(peticion: &PeticionDeLanzamiento, sistema: Sistema) -> Vec<&'static str> {
    let lo_fija_el_perfil = peticion.argumentos_extra.iter().any(|argumento| {
        argumento
            .strip_prefix(CLAVE_DEL_SHELL_CON_LOGIN)
            .is_some_and(|resto| resto.starts_with('='))
    });
    if sistema == Sistema::Windows && !lo_fija_el_perfil {
        SIN_LOGIN_EN_WINDOWS.to_vec()
    } else {
        Vec::new()
    }
}

/// Carpeta de la cuenta de Codex con que se abre la sesión: la que pone el ajuste de la cuenta o,
/// si el ajuste quita CODEX_HOME, la de por defecto en la carpeta personal. Nada si no se sabe.
fn carpeta_de_la_cuenta_codex(
    peticion: &PeticionDeLanzamiento,
    entorno: &dyn EntornoDelSistema,
) -> Option<PathBuf> {
    match &peticion.ajuste_de_entorno {
        Some(AjusteDeEntorno::Poner { valor, .. }) => Some(valor.clone()),
        Some(AjusteDeEntorno::Quitar { .. }) => entorno.carpeta_personal().map(|personal| {
            deteccion_agentes::Herramienta::CodexCli.carpeta_por_defecto(&personal)
        }),
        None => None,
    }
}

/// Indica si el socket del servicio de Codex de esa carpeta de cuenta
/// ([`SOCKET_DEL_SERVICIO_CODEX`]) pasa de [`MAXIMO_DE_LA_RUTA_DEL_SOCKET`] bytes.
fn socket_demasiado_largo(carpeta_de_la_cuenta: &Path) -> bool {
    let socket = SOCKET_DEL_SERVICIO_CODEX
        .iter()
        .fold(carpeta_de_la_cuenta.to_path_buf(), |ruta, parte| {
            ruta.join(parte)
        });
    socket.as_os_str().as_encoded_bytes().len() > MAXIMO_DE_LA_RUTA_DEL_SOCKET
}

/// Opciones `-c shell_environment_policy.set.<variable>=<valor>` con GESTOR_AGENTE y
/// GESTOR_PROYECTO, para que lleguen a las órdenes de esta sesión de Codex aunque el servicio
/// que las ejecuta lo arrancase otra ([`CLAVE_VARIABLES_DE_ORDENES_CODEX`]). Van antes de los
/// argumentos del perfil: la identidad y la carpeta las fija Gestor. Devuelve el error si la
/// carpeta no es Unicode válido.
fn variables_de_ordenes_codex(
    peticion: &PeticionDeLanzamiento,
) -> Result<Vec<String>, ErrorDeLanzamiento> {
    let variables = [
        asignacion_de_identidad(peticion),
        asignacion_de_proyecto(peticion)?,
    ];
    Ok(variables
        .iter()
        .flat_map(|variable| {
            [
                OPCION_CONFIGURACION_CODEX.to_owned(),
                format!(
                    "{CLAVE_VARIABLES_DE_ORDENES_CODEX}.{}={}",
                    variable.nombre,
                    cadena_toml(variable.valor)
                ),
            ]
        })
        .collect())
}

/// Permisos con que se abre Codex ([`PERMISOS_DE_CODEX`], más [`PREFERIR_MXC`] en Windows): lee,
/// escribe en el proyecto y usa la red sin pedir aprobación, dentro de su sandbox. Comprobado
/// con codex exec 0.167.1 en Windows 11 el 2026-11-22, sin ninguna aprobación. Si el perfil ya
/// fija el sandbox o la aprobación, con una opción o con una clave de configuración, manda el
/// perfil y no se añade nada.
fn permisos_de_codex(peticion: &PeticionDeLanzamiento, sistema: Sistema) -> Vec<&'static str> {
    if peticion
        .argumentos_extra
        .iter()
        .any(|argumento| fija_permisos_de_codex(argumento))
    {
        return Vec::new();
    }
    let mut permisos = PERMISOS_DE_CODEX.to_vec();
    if sistema == Sistema::Windows {
        permisos.extend(PREFERIR_MXC);
    }
    permisos
}

/// Indica si un argumento del perfil fija los permisos de Codex: una de
/// [`OPCIONES_DE_PERMISOS_DE_CODEX`], sola o con «=valor», o una de
/// [`CLAVES_DE_PERMISOS_DE_CODEX`] seguida de «=» o «.», como el valor de un `-c`.
fn fija_permisos_de_codex(argumento: &str) -> bool {
    let con_valor = |prefijo: &str, separadores: &[char]| {
        argumento
            .strip_prefix(prefijo)
            .is_some_and(|resto| resto.starts_with(separadores))
    };
    OPCIONES_DE_PERMISOS_DE_CODEX
        .iter()
        .any(|opcion| argumento == *opcion || con_valor(opcion, &['=']))
        || CLAVES_DE_PERMISOS_DE_CODEX
            .iter()
            .any(|clave| con_valor(clave, &['=', '.']))
}

/// Cómo se abre agy en el proyecto de la carpeta: sus opciones, los archivos que hay que escribir
/// antes y lo que la terminal enseña antes.
struct ProyectoParaAgy {
    opciones: Vec<String>,
    archivos_a_escribir: Vec<(PathBuf, String)>,
    previo: PrevioDeTerminal,
}

/// Opciones de agy para abrir la sesión en el proyecto de la carpeta: `--project <id>` si lo
/// tiene y `--new-project` si los proyectos se leen y ninguno la tiene. Si no se entiende ningún
/// proyecto, decide por los nombres de sus archivos ([`proyecto_de_agy_sin_formato`]).
fn proyecto_para_agy(
    peticion: &PeticionDeLanzamiento,
    entorno: &dyn EntornoDelSistema,
) -> ProyectoParaAgy {
    let opciones = match entorno.proyecto_de_agy(&peticion.carpeta_proyecto) {
        crate::agy::ProyectoDeAgy::Encontrado(id) => vec![OPCION_PROYECTO_AGY.to_owned(), id],
        crate::agy::ProyectoDeAgy::Falta => vec![OPCION_PROYECTO_NUEVO_AGY.to_owned()],
        crate::agy::ProyectoDeAgy::Ilegible => {
            return proyecto_de_agy_sin_formato(peticion, entorno)
        }
    };
    ProyectoParaAgy {
        opciones,
        archivos_a_escribir: Vec::new(),
        previo: PrevioDeTerminal::Ninguno,
    }
}

/// agy cuyos proyectos no se entienden: decide con [`crate::agy::decidir_sin_formato`], leyendo
/// y anotando en la carpeta del agente dentro de .gestor. Sin identidad válida no hay carpeta
/// donde anotar, y se abre siempre con un proyecto nuevo.
fn proyecto_de_agy_sin_formato(
    peticion: &PeticionDeLanzamiento,
    entorno: &dyn EntornoDelSistema,
) -> ProyectoParaAgy {
    use crate::agy::{
        decidir_sin_formato, ids_del_texto, texto_de_ids, DecisionSinFormato,
        ARCHIVO_DEL_PROYECTO_ADOPTADO, ARCHIVO_DE_PROYECTOS_ANTERIORES, AVISO_DE_VARIOS_PROYECTOS,
    };
    let carpeta = canal::identidad::Identidad::leer(&peticion.identidad)
        .ok()
        .map(|identidad| {
            peticion
                .carpeta_proyecto
                .join(canal::contrato::CARPETA_GESTOR)
                .join(identidad.nombre_de_archivos())
        });
    let leer = |archivo: &str| {
        carpeta
            .as_ref()
            .and_then(|carpeta| entorno.leer_texto(&carpeta.join(archivo)))
            .map(|texto| ids_del_texto(&texto))
    };
    let ids = entorno.ids_de_proyectos_agy();
    let guardado = leer(ARCHIVO_DEL_PROYECTO_ADOPTADO).and_then(|ids| ids.into_iter().next());
    let antes = leer(ARCHIVO_DE_PROYECTOS_ANTERIORES);
    let anotar = |archivo: &str, ids: &[String]| -> Vec<(PathBuf, String)> {
        carpeta
            .iter()
            .map(|carpeta| (carpeta.join(archivo), texto_de_ids(ids)))
            .collect()
    };
    match decidir_sin_formato(&ids, guardado.as_deref(), antes.as_deref()) {
        DecisionSinFormato::Usar { id, adoptado } => ProyectoParaAgy {
            archivos_a_escribir: if adoptado {
                anotar(ARCHIVO_DEL_PROYECTO_ADOPTADO, std::slice::from_ref(&id))
            } else {
                Vec::new()
            },
            opciones: vec![OPCION_PROYECTO_AGY.to_owned(), id],
            previo: PrevioDeTerminal::Ninguno,
        },
        DecisionSinFormato::Nuevo {
            anotar: actuales,
            varios_nuevos,
        } => ProyectoParaAgy {
            opciones: vec![OPCION_PROYECTO_NUEVO_AGY.to_owned()],
            archivos_a_escribir: anotar(ARCHIVO_DE_PROYECTOS_ANTERIORES, &actuales)
                .into_iter()
                .chain(anotar(ARCHIVO_DEL_PROYECTO_ADOPTADO, &[]))
                .collect(),
            previo: if varios_nuevos {
                PrevioDeTerminal::Aviso(AVISO_DE_VARIOS_PROYECTOS)
            } else {
                PrevioDeTerminal::Ninguno
            },
        },
    }
}

/// Gemini con agy en una terminal, en la carpeta del proyecto, con GESTOR_AGENTE (agy la pasa a
/// las órdenes de su agente: comprobado con agy 1.5.5) y los argumentos del perfil. agy no tiene
/// variable documentada para su carpeta de configuración, así que no se fija ninguna.
fn plan_de_gemini(
    peticion: &PeticionDeLanzamiento,
    sistema: Sistema,
    entorno: &dyn EntornoDelSistema,
) -> Result<PlanDeLanzamiento, ErrorDeLanzamiento> {
    let ejecutable = ejecutable_de(peticion, sistema, entorno)?;
    let proyecto = proyecto_para_agy(peticion, entorno);
    plan_en_terminal(
        OrdenDeTerminal {
            titulo: titulo(peticion),
            variables: vec![
                asignacion_de_identidad(peticion),
                asignacion_de_proyecto(peticion)?,
            ],
            quitadas: Vec::new(),
            carpeta: &peticion.carpeta_proyecto,
            programa: &ejecutable,
            argumentos: proyecto
                .opciones
                .iter()
                .map(String::as_str)
                .chain(argumentos_del_perfil(peticion))
                .chain(
                    mensaje_inicial(peticion)
                        .into_iter()
                        .flat_map(|mensaje| [OPCION_MENSAJE_AGY, mensaje]),
                )
                .collect(),
            carpetas_a_crear: Vec::new(),
            archivos_a_escribir: proyecto.archivos_a_escribir,
            previo: proyecto.previo,
        },
        sistema,
        entorno,
    )
}

/// Programa que en Windows tiene un instalador oficial que lo deja en una carpeta conocida bajo
/// %LOCALAPPDATA%.
struct ProgramaConInstalador<'a> {
    /// Nombre del ejecutable, sin extensión.
    nombre: &'a str,
    /// Extensiones que se prueban en Windows, por orden; la primera es la del ejecutable que deja
    /// el instalador.
    extensiones_windows: &'a [&'a str],
    /// Carpetas, bajo %LOCALAPPDATA%, donde lo deja su instalador.
    carpetas_del_instalador: &'a [&'a str],
}

/// Busca un programa con instalador oficial (agy y Codex CLI): en Windows, primero donde lo deja
/// ese instalador, bajo %LOCALAPPDATA%; después, como cualquier otro ejecutable (~/.local/bin y el
/// PATH, y en Linux también /usr/local/bin y /usr/bin). Es el mismo orden que deja el instalador
/// de Codex, que pone su carpeta delante en el PATH si encuentra otra instalación.
fn buscar_con_instalador(
    programa: &ProgramaConInstalador<'_>,
    sistema: Sistema,
    entorno: &dyn EntornoDelSistema,
) -> Option<PathBuf> {
    let instalado = match (sistema, programa.extensiones_windows.first()) {
        (Sistema::Windows, Some(extension)) => entorno.carpeta_de_datos_locales().map(|local| {
            programa
                .carpetas_del_instalador
                .iter()
                .fold(local, |ruta, parte| ruta.join(parte))
                .join(format!("{}{extension}", programa.nombre))
        }),
        _ => None,
    };
    instalado.filter(|ruta| entorno.existe(ruta)).or_else(|| {
        buscar_ejecutable(
            programa.nombre,
            programa.extensiones_windows,
            sistema,
            entorno,
        )
    })
}

/// Mensaje inicial de la petición, si lo hay y no está en blanco.
fn mensaje_inicial(peticion: &PeticionDeLanzamiento) -> Option<&str> {
    peticion
        .mensaje_inicial
        .as_deref()
        .filter(|mensaje| !mensaje.trim().is_empty())
}

/// Los argumentos del perfil como texto, para el guion de la terminal.
fn argumentos_del_perfil(peticion: &PeticionDeLanzamiento) -> Vec<&str> {
    peticion
        .argumentos_extra
        .iter()
        .map(String::as_str)
        .collect()
}

/// Programator con `--ruta <carpeta del proyecto>`, desde la carpeta de su ejecutable para que
/// encuentre su programator.toml. Es un programa de consola: en Windows se abre en una consola
/// nueva y en Linux dentro de un emulador de terminal, porque allí no hay consola que crear.
fn plan_de_programator(
    peticion: &PeticionDeLanzamiento,
    sistema: Sistema,
    entorno: &dyn EntornoDelSistema,
) -> Result<PlanDeLanzamiento, ErrorDeLanzamiento> {
    let perfil_incompleto = |detalle: &str| ErrorDeLanzamiento::PerfilIncompleto {
        identidad: peticion.identidad.clone(),
        detalle: detalle.to_owned(),
    };
    let ejecutable = ejecutable_de(peticion, sistema, entorno)?;
    let carpeta = ejecutable
        .parent()
        .filter(|c| !c.as_os_str().is_empty())
        .map(Path::to_path_buf)
        .ok_or_else(|| perfil_incompleto(textos::PROGRAMATOR_SIN_CARPETA))?;
    if sistema == Sistema::Linux {
        return plan_en_terminal(
            OrdenDeTerminal {
                titulo: titulo(peticion),
                variables: vec![asignacion_de_identidad(peticion)],
                quitadas: Vec::new(),
                carpeta: &carpeta,
                programa: &ejecutable,
                argumentos: vec![
                    OPCION_RUTA_PROGRAMATOR,
                    como_texto(&peticion.carpeta_proyecto)?,
                ],
                carpetas_a_crear: Vec::new(),
                archivos_a_escribir: Vec::new(),
                previo: PrevioDeTerminal::Ninguno,
            },
            sistema,
            entorno,
        );
    }
    Ok(PlanDeLanzamiento {
        programa: ejecutable,
        argumentos: vec![
            OsString::from(OPCION_RUTA_PROGRAMATOR),
            peticion.carpeta_proyecto.clone().into_os_string(),
        ],
        variables: vec![variable_de_identidad(peticion)],
        carpeta,
        carpetas_a_crear: Vec::new(),
        archivos_a_escribir: Vec::new(),
    })
}

/// La variable GESTOR_AGENTE con la identidad de la petición.
fn variable_de_identidad(peticion: &PeticionDeLanzamiento) -> (String, OsString) {
    (
        VARIABLE_IDENTIDAD.to_owned(),
        OsString::from(&peticion.identidad),
    )
}

/// Busca un ejecutable como la 2.3.2. En Windows: ~/.local/bin y después cada carpeta del PATH,
/// con las extensiones dadas. En Linux: ~/.local/bin, /usr/local/bin y /usr/bin, y después el
/// PATH (la 2.3.2 solo hacía esto último para Codex; para Claude caía al nombre a secas, que el
/// intérprete busca igualmente en el PATH).
fn buscar_ejecutable(
    nombre: &str,
    extensiones_windows: &[&str],
    sistema: Sistema,
    entorno: &dyn EntornoDelSistema,
) -> Option<PathBuf> {
    let local = entorno
        .carpeta_personal()
        .map(|personal| personal.join(".local").join("bin"));
    match sistema {
        Sistema::Windows => local
            .and_then(|carpeta| {
                extensiones_windows
                    .iter()
                    .map(|ext| carpeta.join(format!("{nombre}{ext}")))
                    .find(|candidato| entorno.existe(candidato))
            })
            .or_else(|| entorno.buscar_en_path(nombre, extensiones_windows)),
        Sistema::Linux => local
            .into_iter()
            .chain(CARPETAS_SISTEMA_LINUX.iter().map(PathBuf::from))
            .map(|carpeta| carpeta.join(nombre))
            .find(|candidato| entorno.existe(candidato))
            .or_else(|| entorno.buscar_en_path(nombre, &[])),
    }
}
