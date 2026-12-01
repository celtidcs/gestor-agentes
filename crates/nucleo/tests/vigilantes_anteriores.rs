//! Barreras de qué procesos en marcha son vigilantes de una versión anterior en un
//! proyecto, con una tabla de procesos de mentira.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, missing_docs)]

use std::path::{Path, PathBuf};

use nucleo::proyecto::vigilantes_anteriores::{anteriores, Anterioridad, ProcesoEnMarcha};

const RAIZ: &str = "/p/proyecto";
/// Momento en que se escribió la copia actual del vigilante.
const COPIA_ACTUAL: u64 = 1_000;

fn proceso(
    pid: u32,
    arranque: u64,
    ejecutable: &str,
    carpeta: &str,
    argumentos: &[&str],
) -> ProcesoEnMarcha {
    ProcesoEnMarcha {
        pid,
        arranque,
        ejecutable: Some(PathBuf::from(ejecutable)),
        carpeta: Some(PathBuf::from(carpeta)),
        argumentos: argumentos.iter().map(|a| (*a).to_owned()).collect(),
    }
}

fn vigilante(nombre: &str) -> String {
    format!("{RAIZ}/.gestor/vigilante/{nombre}")
}

fn pids(lista: &[(&ProcesoEnMarcha, Anterioridad)]) -> Vec<(u32, Anterioridad)> {
    lista.iter().map(|(p, motivo)| (p.pid, *motivo)).collect()
}

#[test]
fn un_vigilante_arrancado_antes_de_la_copia_actual_es_anterior_y_uno_posterior_no() {
    let procesos = [
        proceso(
            1,
            900,
            &vigilante("gestor-vigilante"),
            RAIZ,
            &["--hasta-cambio"],
        ),
        proceso(
            2,
            1_100,
            &vigilante("gestor-vigilante"),
            RAIZ,
            &["--hasta-cambio"],
        ),
        proceso(3, COPIA_ACTUAL, &vigilante("gestor-vigilante"), RAIZ, &[]),
    ];
    assert_eq!(
        pids(&anteriores(&procesos, Path::new(RAIZ), Some(COPIA_ACTUAL))),
        [(1, Anterioridad::CopiaAnterior)]
    );
}

#[test]
fn la_copia_apartada_y_la_borrada_en_linux_tambien_son_del_proyecto() {
    let procesos = [
        proceso(1, 10, &vigilante("gestor-vigilante.exe.anterior"), "/", &[]),
        proceso(2, 10, &vigilante("gestor-vigilante (deleted)"), "/", &[]),
    ];
    assert_eq!(
        pids(&anteriores(&procesos, Path::new(RAIZ), Some(COPIA_ACTUAL))),
        [
            (1, Anterioridad::CopiaAnterior),
            (2, Anterioridad::CopiaAnterior)
        ]
    );
}

#[test]
fn los_guiones_de_antes_de_la_3_6_0_lanzados_en_el_proyecto_son_anteriores() {
    let procesos = [
        proceso(
            1,
            5_000,
            "/usr/bin/bash",
            RAIZ,
            &[
                "bash",
                ".gestor/vigilante/vigilar-canal.sh",
                "--hasta-cambio",
            ],
        ),
        proceso(
            2,
            5_000,
            "C:/Windows/powershell.exe",
            RAIZ,
            &[
                "powershell",
                "-NoProfile",
                "-File",
                ".gestor\\vigilante\\vigilar-canal.ps1",
            ],
        ),
    ];
    assert_eq!(
        pids(&anteriores(&procesos, Path::new(RAIZ), Some(COPIA_ACTUAL))),
        [(1, Anterioridad::Guion), (2, Anterioridad::Guion)]
    );
}

#[test]
fn los_vigilantes_y_guiones_de_otro_proyecto_no_se_tocan() {
    let otro = "/p/otro";
    let procesos = [
        proceso(
            1,
            10,
            "/p/otro/.gestor/vigilante/gestor-vigilante",
            otro,
            &[],
        ),
        proceso(
            2,
            10,
            "/usr/bin/bash",
            otro,
            &["bash", ".gestor/vigilante/vigilar-canal.sh"],
        ),
        // Otro programa en la carpeta del proyecto, aunque arrancara antes.
        proceso(3, 10, "/usr/bin/cargo", RAIZ, &["cargo", "test"]),
        // Otro programa dentro de la carpeta del vigilante del proyecto.
        proceso(5, 10, &vigilante("otro-programa"), RAIZ, &[]),
        // Un gestor-vigilante fuera de la carpeta del vigilante del proyecto.
        proceso(4, 10, &format!("{RAIZ}/gestor-vigilante"), RAIZ, &[]),
    ];
    assert!(anteriores(&procesos, Path::new(RAIZ), Some(COPIA_ACTUAL)).is_empty());
}

#[test]
fn sin_saber_cuando_se_escribio_la_copia_actual_solo_se_marcan_los_guiones() {
    let procesos = [
        proceso(1, 10, &vigilante("gestor-vigilante"), RAIZ, &[]),
        proceso(
            2,
            10,
            "/usr/bin/bash",
            RAIZ,
            &["bash", ".gestor/vigilante/vigilar-canal.sh"],
        ),
    ];
    assert_eq!(
        pids(&anteriores(&procesos, Path::new(RAIZ), None)),
        [(2, Anterioridad::Guion)]
    );
}

#[test]
fn sin_ejecutable_ni_carpeta_conocidos_no_se_marca_nada() {
    let procesos = [ProcesoEnMarcha {
        pid: 1,
        arranque: 10,
        ejecutable: None,
        carpeta: None,
        argumentos: vec![
            String::from("bash"),
            String::from(".gestor/vigilante/vigilar-canal.sh"),
        ],
    }];
    assert!(anteriores(&procesos, Path::new(RAIZ), Some(COPIA_ACTUAL)).is_empty());
}
