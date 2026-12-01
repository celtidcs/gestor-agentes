//! Barreras de dos ajustes de la apertura de Codex. En Windows sus órdenes van sin shell de login,
//! porque el perfil de PowerShell del usuario no se puede cargar dentro de su entorno aislado. Y
//! si la carpeta de la cuenta deja la ruta del socket de su servicio de fondo
//! (<cuenta>/app-server-control/app-server-control.sock) por encima de 107 bytes, la terminal lo
//! avisa antes de abrir Codex.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::field_reassign_with_default,
    missing_docs
)]

mod comun;

use std::path::PathBuf;

use comun::{guion_bash, guion_powershell, peticion, plan, EntornoDeEnsayo};
use lanzador::{
    AjusteDeEntorno, Herramienta, PeticionDeLanzamiento, Sistema,
    AVISO_DE_CUENTA_CODEX_CON_RUTA_LARGA,
};

/// Lo que la ruta del socket añade a la carpeta de la cuenta: dos separadores,
/// «app-server-control» (18 bytes) y «app-server-control.sock» (23 bytes).
const BYTES_QUE_ANADE_EL_SOCKET: usize = 43;

/// Bytes que puede medir la ruta del socket.
const MAXIMO_DEL_SOCKET: usize = 107;

const CODEX: &str = "/bin/codex";

/// Una carpeta de cuenta cuyo socket mide exactamente `bytes_del_socket` bytes.
fn carpeta_con_socket_de(bytes_del_socket: usize) -> PathBuf {
    let largo = bytes_del_socket - BYTES_QUE_ANADE_EL_SOCKET;
    PathBuf::from(format!("/{}", "c".repeat(largo - 1)))
}

fn codex_con_cuenta(carpeta: PathBuf) -> PeticionDeLanzamiento {
    let mut p = peticion(Herramienta::Codex);
    p.ejecutable = Some(PathBuf::from(CODEX));
    p.ajuste_de_entorno = Some(AjusteDeEntorno::Poner {
        variable: "CODEX_HOME",
        valor: carpeta,
    });
    p
}

fn entorno() -> EntornoDeEnsayo {
    EntornoDeEnsayo::default().con_archivo(CODEX)
}

#[test]
fn la_carpeta_de_prueba_da_el_socket_justo_del_largo_pedido() {
    let carpeta = carpeta_con_socket_de(MAXIMO_DEL_SOCKET);
    let socket = carpeta
        .join("app-server-control")
        .join("app-server-control.sock");
    assert_eq!(socket.as_os_str().len(), MAXIMO_DEL_SOCKET);
}

#[test]
fn con_un_socket_de_108_bytes_la_terminal_avisa_antes_de_abrir_codex() {
    let p = codex_con_cuenta(carpeta_con_socket_de(MAXIMO_DEL_SOCKET + 1));
    let windows = guion_powershell(&plan(&p, Sistema::Windows, &entorno()));
    let aviso = windows
        .find(AVISO_DE_CUENTA_CODEX_CON_RUTA_LARGA)
        .expect("avisa en Windows");
    let vigilante = windows.find("--persistente").expect("lanza el vigilante");
    let programa = windows.find(CODEX).expect("abre Codex");
    assert!(vigilante < aviso && aviso < programa, "{windows}");
    let linux = guion_bash(&plan(&p, Sistema::Linux, &entorno()));
    let aviso = linux
        .find(AVISO_DE_CUENTA_CODEX_CON_RUTA_LARGA)
        .expect("avisa en Linux");
    let programa = linux.find(CODEX).expect("abre Codex");
    assert!(aviso < programa, "{linux}");
}

#[test]
fn con_un_socket_de_107_bytes_no_hay_aviso() {
    let p = codex_con_cuenta(carpeta_con_socket_de(MAXIMO_DEL_SOCKET));
    for guion in [
        guion_powershell(&plan(&p, Sistema::Windows, &entorno())),
        guion_bash(&plan(&p, Sistema::Linux, &entorno())),
    ] {
        assert!(
            !guion.contains(AVISO_DE_CUENTA_CODEX_CON_RUTA_LARGA),
            "{guion}"
        );
        assert!(guion.contains("--persistente"), "{guion}");
    }
}

#[test]
fn la_cuenta_por_defecto_se_mide_en_la_carpeta_personal() {
    let aviso_con = |personal: PathBuf| {
        let mut p = codex_con_cuenta(PathBuf::new());
        p.ajuste_de_entorno = Some(AjusteDeEntorno::Quitar {
            variable: "CODEX_HOME",
        });
        let mut e = entorno();
        e.personal = Some(personal);
        guion_powershell(&plan(&p, Sistema::Windows, &e))
            .contains(AVISO_DE_CUENTA_CODEX_CON_RUTA_LARGA)
    };
    // «.codex» y su separador son 7 bytes de la carpeta de la cuenta.
    let personal_de = |bytes_del_socket: usize| {
        let largo = bytes_del_socket - BYTES_QUE_ANADE_EL_SOCKET - 7;
        PathBuf::from(format!("/{}", "p".repeat(largo - 1)))
    };
    assert!(aviso_con(personal_de(MAXIMO_DEL_SOCKET + 1)));
    assert!(!aviso_con(personal_de(MAXIMO_DEL_SOCKET)));
    assert!(!aviso_con(PathBuf::from("/home/u")));
}

#[test]
fn en_windows_las_ordenes_de_codex_van_sin_shell_de_login() {
    let p = codex_con_cuenta(PathBuf::from("/cfg/codex2"));
    let windows = guion_powershell(&plan(&p, Sistema::Windows, &entorno()));
    assert!(
        windows.contains("'-c' 'allow_login_shell=false'"),
        "{windows}"
    );
    let linux = guion_bash(&plan(&p, Sistema::Linux, &entorno()));
    assert!(!linux.contains("allow_login_shell"), "{linux}");
}

#[test]
fn si_el_perfil_fija_el_shell_de_login_manda_el_perfil() {
    let mut p = codex_con_cuenta(PathBuf::from("/cfg/codex2"));
    p.argumentos_extra = vec!["-c".to_owned(), "allow_login_shell=true".to_owned()];
    let windows = guion_powershell(&plan(&p, Sistema::Windows, &entorno()));
    assert!(windows.contains("'allow_login_shell=true'"), "{windows}");
    assert!(!windows.contains("allow_login_shell=false"), "{windows}");
    // Otra clave que empieza igual no es la del shell de login.
    p.argumentos_extra = vec!["-c".to_owned(), "allow_login_shell_x=1".to_owned()];
    let windows = guion_powershell(&plan(&p, Sistema::Windows, &entorno()));
    assert!(windows.contains("'allow_login_shell=false'"), "{windows}");
}
