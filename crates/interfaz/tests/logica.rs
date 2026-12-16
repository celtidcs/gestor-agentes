//! Barreras de las piezas puras de la interfaz: fechas, orden, rutas de arranque y perfiles.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use gestor_agentes::perfiles::Disponibilidad;
use gestor_agentes::{fecha, icono, orden, perfiles, rutas, tema, textos};
use jiff::civil::DateTime;
use jiff::tz::{Offset, TimeZone};
use jiff::ZonedDateTime;
use lanzador::{Herramienta, Sistema};
use nucleo::agentes::TipoAgente;
use nucleo::configuracion::{HerramientaDelPerfil, PerfilDeAgente};

fn zona(horas: i8) -> TimeZone {
    TimeZone::fixed(Offset::from_hours(horas).unwrap_or_else(|_| unreachable!()))
}

/// Fecha y hora en la zona de `horas`, con `nanosegundos` de fracción.
#[allow(clippy::too_many_arguments)]
fn en_zona(
    horas: i8,
    (anio, mes, dia): (i16, i8, i8),
    (hora, minuto, segundo): (i8, i8, i8),
    nanosegundos: i32,
) -> ZonedDateTime {
    DateTime::new(anio, mes, dia, hora, minuto, segundo, nanosegundos)
        .and_then(|civil| civil.to_zoned_datetime(zona(horas)))
        .unwrap_or_else(|_| unreachable!())
}

// Fechas

#[test]
fn fecha_con_desfase_se_muestra_en_la_zona_local() {
    let texto = fecha::mostrar("2026-11-10T12:30:15.1234567+01:00", &zona(3));
    assert_eq!(texto, "10/11/2026 14:30");
}

#[test]
fn fecha_en_utc_con_z_tambien_se_lee() {
    assert_eq!(
        fecha::mostrar("2026-01-02T23:05:00Z", &zona(1)),
        "03/01/2026 00:05"
    );
}

#[test]
fn fecha_sin_desfase_se_muestra_tal_cual() {
    assert_eq!(
        fecha::mostrar("2025-03-04T05:06:07", &zona(5)),
        "04/03/2025 05:06"
    );
    assert_eq!(
        fecha::mostrar("2025-03-04T05:06:07.5", &zona(5)),
        "04/03/2025 05:06"
    );
}

#[test]
fn fecha_invalida_o_vacia_no_muestra_nada() {
    assert_eq!(fecha::mostrar("", &zona(0)), "");
    assert_eq!(fecha::mostrar("ayer", &zona(0)), "");
}

#[test]
fn fecha_se_escribe_con_siete_decimales_y_desfase() {
    let momento = en_zona(1, (2026, 11, 10), (18, 20, 5), 123_456_789);
    assert_eq!(fecha::iso(&momento), "2026-11-10T18:20:05.1234567+01:00");
}

#[test]
fn fecha_sin_fraccion_lleva_siete_ceros_y_desfase_negativo() {
    let momento = en_zona(-5, (2026, 1, 2), (3, 4, 5), 0);
    assert_eq!(fecha::iso(&momento), "2026-01-02T03:04:05.0000000-05:00");
}

#[test]
fn fecha_escrita_se_vuelve_a_leer_igual() {
    let momento = en_zona(2, (2026, 7, 8), (9, 10, 11), 0);
    assert_eq!(
        fecha::mostrar(&fecha::iso(&momento), &zona(2)),
        "08/07/2026 09:10"
    );
}

// Orden

fn ordenados(nombres: &[&str]) -> Vec<String> {
    let mut lista: Vec<String> = nombres.iter().map(|n| (*n).to_owned()).collect();
    lista.sort_by(|a, b| orden::comparar_nombres(a, b));
    lista
}

#[test]
fn orden_ignora_mayusculas_y_tildes() {
    assert_eq!(
        ordenados(&["beta", "Álvaro", "alba", "Alzar"]),
        ["alba", "Álvaro", "Alzar", "beta"]
    );
}

#[test]
fn orden_pone_la_enie_entre_la_ene_y_la_o() {
    assert_eq!(
        ordenados(&["oso", "ñu", "nube", "Ñandú"]),
        ["nube", "Ñandú", "ñu", "oso"]
    );
}

#[test]
fn orden_desempata_por_tilde_y_luego_por_texto_exacto() {
    // «Pena» y «pena» solo difieren en la mayúscula: decide el texto exacto, y «P» va antes.
    assert_eq!(
        ordenados(&["peña", "pena", "Pena"]),
        ["Pena", "pena", "peña"]
    );
    assert_eq!(ordenados(&["cafe", "café"]), ["cafe", "café"]);
}

#[test]
fn ruta_igual_sin_distinguir_mayusculas() {
    assert!(orden::misma_ruta(r"C:\Proyectos\Uno", r"c:\proyectos\UNO"));
    assert!(orden::misma_ruta("/home/Ñu", "/home/ñU"));
    assert!(!orden::misma_ruta("/home/uno", "/home/uno/"));
    assert!(!orden::misma_ruta("/home/uno", "/home/dos"));
}

// Rutas de arranque

fn variables(pares: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<OsString> {
    move |nombre| {
        pares
            .iter()
            .find(|(clave, _)| *clave == nombre)
            .map(|(_, valor)| OsString::from(valor))
    }
}

#[test]
fn datos_junto_al_ejecutable() {
    assert_eq!(
        rutas::carpeta_de_datos(Path::new("/opt/gestor/gestor-agentes")),
        Some(PathBuf::from("/opt/gestor").join("datos"))
    );
    assert_eq!(rutas::carpeta_de_datos(Path::new("")), None);
}

#[test]
fn datos_de_aplicacion_en_windows_es_appdata() {
    let resultado = rutas::datos_de_aplicacion(
        Sistema::Windows,
        variables(&[("APPDATA", r"C:\Users\u\AppData\Roaming"), ("HOME", "/no")]),
    );
    assert_eq!(
        resultado,
        Some(PathBuf::from(r"C:\Users\u\AppData\Roaming"))
    );
    assert_eq!(
        rutas::datos_de_aplicacion(Sistema::Windows, variables(&[("APPDATA", "")])),
        None
    );
}

#[test]
fn datos_de_aplicacion_en_linux_prefiere_xdg_absoluta() {
    let con_xdg = variables(&[("XDG_CONFIG_HOME", "/xdg"), ("HOME", "/home/u")]);
    assert_eq!(
        rutas::datos_de_aplicacion(Sistema::Linux, con_xdg),
        Some(PathBuf::from("/xdg"))
    );

    let xdg_relativa = variables(&[("XDG_CONFIG_HOME", "relativa"), ("HOME", "/home/u")]);
    assert_eq!(
        rutas::datos_de_aplicacion(Sistema::Linux, xdg_relativa),
        Some(PathBuf::from("/home/u").join(".config"))
    );

    let solo_home = variables(&[("XDG_CONFIG_HOME", ""), ("HOME", "/home/u")]);
    assert_eq!(
        rutas::datos_de_aplicacion(Sistema::Linux, solo_home),
        Some(PathBuf::from("/home/u").join(".config"))
    );
    assert_eq!(
        rutas::datos_de_aplicacion(Sistema::Linux, variables(&[])),
        None
    );
}

// Perfiles

fn perfil(tipo: HerramientaDelPerfil, instancia: u32) -> PerfilDeAgente {
    PerfilDeAgente::new(tipo, instancia)
}

#[test]
fn etiquetas_sin_la_aplicacion_porque_todos_se_abren_en_terminal() {
    assert_eq!(
        perfiles::etiqueta(&perfil(HerramientaDelPerfil::Claude, 2)),
        "Abrir · Claude 2"
    );
    assert_eq!(
        perfiles::etiqueta(&perfil(HerramientaDelPerfil::Codex, 1)),
        "Abrir · Codex 1"
    );
    assert_eq!(
        perfiles::etiqueta(&perfil(HerramientaDelPerfil::Gemini, 1)),
        "Abrir · Gemini 1"
    );
    assert_eq!(
        perfiles::etiqueta(&perfil(HerramientaDelPerfil::Programator, 1)),
        "Abrir · Programator 1"
    );
}

#[test]
fn cada_herramienta_del_perfil_va_a_la_suya_del_lanzador() {
    let pares = [
        (HerramientaDelPerfil::Claude, Herramienta::Claude),
        (HerramientaDelPerfil::Codex, Herramienta::Codex),
        (HerramientaDelPerfil::Gemini, Herramienta::Gemini),
        (HerramientaDelPerfil::Programator, Herramienta::Programator),
    ];
    for (del_perfil, del_lanzador) in pares {
        assert_eq!(perfiles::herramienta(del_perfil), del_lanzador);
    }
}

#[test]
fn identidad_que_se_prepara() {
    let claude = perfiles::identidad_a_preparar(&perfil(HerramientaDelPerfil::Claude, 2))
        .unwrap_or_else(|| unreachable!());
    assert_eq!((claude.tipo(), claude.instancia()), (TipoAgente::Claude, 2));
    assert!(
        perfiles::identidad_a_preparar(&perfil(HerramientaDelPerfil::Programator, 1)).is_none()
    );
    assert!(perfiles::identidad_a_preparar(&perfil(HerramientaDelPerfil::Gemini, 0)).is_none());
}

#[test]
fn peticion_expande_la_carpeta_personal() {
    let claude = perfil(HerramientaDelPerfil::Claude, 2)
        .con_directorio("~/.claude2")
        .con_ejecutable("~/bin/claude");
    let casa = Path::new("/home/u");
    let peticion = perfiles::peticion(&claude, "Uno", Path::new("/p/uno"), Some(casa));
    assert_eq!(peticion.herramienta, Herramienta::Claude);
    assert_eq!(peticion.identidad, "Claude 2");
    assert_eq!(peticion.nombre_proyecto, "Uno");
    assert_eq!(peticion.carpeta_proyecto, PathBuf::from("/p/uno"));
    assert_eq!(
        peticion.ajuste_de_entorno,
        Some(lanzador::AjusteDeEntorno::Poner {
            variable: "CLAUDE_CONFIG_DIR",
            valor: casa.join(".claude2"),
        })
    );
    assert_eq!(peticion.ejecutable, Some(casa.join("bin/claude")));
}

#[test]
fn peticion_lleva_el_mensaje_inicial_del_nucleo() {
    for herramienta in [
        HerramientaDelPerfil::Claude,
        HerramientaDelPerfil::Codex,
        HerramientaDelPerfil::Gemini,
    ] {
        let peticion = perfiles::peticion(
            &perfil(herramienta, 1),
            "Uno",
            Path::new("/p/uno"),
            Some(Path::new("/home/u")),
        );
        assert_eq!(
            peticion.mensaje_inicial,
            Some(nucleo::plantillas::mensaje_inicial())
        );
    }
}

#[test]
fn peticion_sin_carpeta_personal_deja_la_virgulilla_a_la_vista() {
    let claude = perfil(HerramientaDelPerfil::Claude, 2).con_directorio("~/.claude2");
    let peticion = perfiles::peticion(&claude, "Uno", Path::new("/p/uno"), None);
    assert_eq!(
        peticion.ajuste_de_entorno,
        Some(lanzador::AjusteDeEntorno::Poner {
            variable: "CLAUDE_CONFIG_DIR",
            valor: Path::new("~").join(".claude2"),
        })
    );
    assert_eq!(peticion.ejecutable, None);
}

/// La cuenta por defecto de Claude y de Codex se abre quitando su variable, también
/// si el perfil guardado todavía fija «~/.claude» como hasta la 3.8; agy y Programator no tocan el
/// entorno.
#[test]
fn peticion_de_la_cuenta_por_defecto_quita_la_variable() {
    let casa = Some(Path::new("/home/u"));
    let ajuste = |p: PerfilDeAgente| {
        perfiles::peticion(&p, "Uno", Path::new("/p/uno"), casa).ajuste_de_entorno
    };
    let quitar = |variable| Some(lanzador::AjusteDeEntorno::Quitar { variable });
    assert_eq!(
        ajuste(perfil(HerramientaDelPerfil::Claude, 1)),
        quitar("CLAUDE_CONFIG_DIR")
    );
    assert_eq!(
        ajuste(perfil(HerramientaDelPerfil::Claude, 1).con_directorio("~/.claude")),
        quitar("CLAUDE_CONFIG_DIR")
    );
    assert_eq!(
        ajuste(perfil(HerramientaDelPerfil::Codex, 1)),
        quitar("CODEX_HOME")
    );
    assert_eq!(ajuste(perfil(HerramientaDelPerfil::Gemini, 1)), None);
    assert_eq!(ajuste(perfil(HerramientaDelPerfil::Programator, 1)), None);
}

// Textos con datos

#[test]
fn textos_de_estado_como_la_2_3_2() {
    assert_eq!(
        textos::proyectos_registrados(3),
        "3 proyecto(s) registrado(s)"
    );
    assert_eq!(
        textos::abierto("Claude 2", "Uno", 0),
        "Claude 2 abierto en Uno"
    );
    assert_eq!(
        textos::abierto("Claude 2", "Uno", 4),
        "Claude 2 abierto en Uno; 4 cambio(s) en sus archivos de gestión"
    );
    assert_eq!(
        textos::preparando("Uno", "Codex 1"),
        "Preparando Uno para Codex 1…"
    );
}

// Argumentos, aviso de instrucciones cortadas y disponibilidad.

fn con_argumentos(tipo: HerramientaDelPerfil, argumentos: &[&str]) -> PerfilDeAgente {
    perfil(tipo, 1).con_argumentos(argumentos.iter().copied())
}

#[test]
fn la_peticion_lleva_los_argumentos_del_perfil() {
    let gemini = con_argumentos(
        HerramientaDelPerfil::Gemini,
        &["--model", "m", "--effort", "high"],
    );
    let peticion = perfiles::peticion(&gemini, "Uno", Path::new("/p/uno"), None);
    assert_eq!(peticion.herramienta, Herramienta::Gemini);
    assert_eq!(
        peticion.argumentos_extra,
        ["--model", "m", "--effort", "high"]
    );
    let claude = perfiles::peticion(
        &perfil(HerramientaDelPerfil::Claude, 1),
        "Uno",
        Path::new("/p/uno"),
        None,
    );
    assert!(claude.argumentos_extra.is_empty());
}

#[test]
fn sin_ejecutable_no_esta_disponible_aunque_tenga_cuenta() {
    assert_eq!(
        perfiles::disponibilidad(None, None),
        Disponibilidad::SinEjecutable
    );
    assert_eq!(
        perfiles::disponibilidad(None, Some((PathBuf::from("/h/.claude2"), true))),
        Disponibilidad::SinEjecutable
    );
}

#[test]
fn con_ejecutable_falta_la_cuenta_si_su_carpeta_no_existe() {
    let programa = PathBuf::from("/bin/claude");
    assert_eq!(
        perfiles::disponibilidad(Some(programa.clone()), None),
        Disponibilidad::Disponible(programa.clone())
    );
    assert_eq!(
        perfiles::disponibilidad(
            Some(programa.clone()),
            Some((PathBuf::from("/h/.claude2"), true))
        ),
        Disponibilidad::Disponible(programa.clone())
    );
    assert_eq!(
        perfiles::disponibilidad(Some(programa), Some((PathBuf::from("/h/.claude2"), false))),
        Disponibilidad::SinCuenta(PathBuf::from("/h/.claude2"))
    );
    assert!(Disponibilidad::Disponible(PathBuf::new()).disponible());
    assert!(!Disponibilidad::SinEjecutable.disponible());
    assert!(!Disponibilidad::SinCuenta(PathBuf::new()).disponible());
}

#[test]
fn claude_y_codex_exigen_su_carpeta_de_cuenta_en_todas_sus_instancias() {
    let casa = Path::new("/h");
    let con_carpeta =
        |tipo, instancia, carpeta: &str| perfil(tipo, instancia).con_directorio(carpeta);
    let exigida = |p: &PerfilDeAgente| perfiles::carpeta_de_cuenta_exigida(p, Some(casa));

    assert_eq!(
        exigida(&con_carpeta(HerramientaDelPerfil::Claude, 2, "~/.claude2")),
        Some(casa.join(".claude2"))
    );
    assert_eq!(
        exigida(&con_carpeta(HerramientaDelPerfil::Codex, 3, "~/.codex3")),
        Some(casa.join(".codex3"))
    );
    // También la primera cuenta, y sin carpeta fijada la de la herramienta.
    assert_eq!(
        exigida(&con_carpeta(HerramientaDelPerfil::Claude, 1, "~/.claude")),
        Some(casa.join(".claude"))
    );
    assert_eq!(
        exigida(&perfil(HerramientaDelPerfil::Claude, 2)),
        Some(casa.join(".claude"))
    );
    assert_eq!(
        exigida(&perfil(HerramientaDelPerfil::Codex, 1)),
        Some(casa.join(".codex"))
    );
    assert_eq!(
        exigida(&con_carpeta(HerramientaDelPerfil::Gemini, 2, "~/.gemini2")),
        None
    );
    assert_eq!(exigida(&perfil(HerramientaDelPerfil::Programator, 1)), None);
}

#[test]
fn carpeta_donde_vive_cada_agente() {
    let casa = Path::new("/h");
    let carpeta = |p: &PerfilDeAgente| perfiles::carpeta_del_agente(p, Some(casa));
    assert_eq!(
        carpeta(&perfil(HerramientaDelPerfil::Claude, 1)),
        Some(casa.join(".claude"))
    );
    assert_eq!(
        carpeta(&perfil(HerramientaDelPerfil::Claude, 2).con_directorio("~/.claude2")),
        Some(casa.join(".claude2"))
    );
    assert_eq!(
        carpeta(&perfil(HerramientaDelPerfil::Codex, 1)),
        Some(casa.join(".codex"))
    );
    assert_eq!(
        carpeta(&perfil(HerramientaDelPerfil::Codex, 1).con_directorio("/cuentas/codex")),
        Some(PathBuf::from("/cuentas/codex"))
    );
    assert_eq!(
        carpeta(&perfil(HerramientaDelPerfil::Gemini, 1)),
        Some(casa.join(".gemini"))
    );
    assert_eq!(carpeta(&perfil(HerramientaDelPerfil::Programator, 1)), None);
    assert_eq!(
        carpeta(
            &perfil(HerramientaDelPerfil::Programator, 1).con_ejecutable("~/App/programator.exe")
        ),
        Some(casa.join("App"))
    );
}

#[test]
fn estado_del_agente_segun_lo_detectado() {
    use perfiles::EstadoDelAgente::{FaltaLaCuenta, Localizado, NoEncontrado, SinComprobar};
    let disponible = Disponibilidad::Disponible(PathBuf::from("/bin/x"));
    let sin_cuenta = Disponibilidad::SinCuenta(PathBuf::from("/h/.c"));
    let estado = perfiles::estado_del_agente;
    let vigente = perfiles::Comprobacion::Vigente;
    assert_eq!(estado(Some(&disponible), vigente), Localizado);
    assert_eq!(estado(Some(&sin_cuenta), vigente), FaltaLaCuenta);
    assert_eq!(
        estado(Some(&Disponibilidad::SinEjecutable), vigente),
        NoEncontrado
    );
    assert_eq!(estado(None, vigente), SinComprobar);
    assert_eq!(
        estado(Some(&disponible), perfiles::Comprobacion::Pendiente),
        SinComprobar
    );
}

/// 3.11.0: la fila del proyecto elegido tiene su propio fondo; las demás conservan las franjas, y
/// la cabecera (fila 0) nunca se pinta como elegida.
#[test]
fn color_de_cada_fila_de_proyectos() {
    use tema::{color_de_fila_de_proyectos as color, SELECCION_DE_FILA};
    let franja = tema::SUPERFICIE_SENALADA;
    assert_eq!(color(0, None, franja), None);
    assert_eq!(color(1, None, franja), Some(franja));
    assert_eq!(color(2, None, franja), None);
    assert_eq!(color(1, Some(0), franja), Some(SELECCION_DE_FILA));
    assert_eq!(color(2, Some(1), franja), Some(SELECCION_DE_FILA));
    assert_eq!(color(0, Some(0), franja), None);
    assert_eq!(color(3, Some(1), franja), Some(franja));
    assert_eq!(color(4, Some(1), franja), None);
    for distinto in [
        tema::SUPERFICIE,
        tema::SUPERFICIE_ALTA,
        tema::SUPERFICIE_SENALADA,
        tema::FONDO,
    ] {
        assert_ne!(SELECCION_DE_FILA, distinto);
    }
}

/// 3.11.0: la razón de contraste sigue la fórmula de WCAG 2.2, con sus extremos.
#[test]
fn contraste_de_wcag_entre_dos_colores() {
    use eframe::egui::Color32;
    let medido = tema::contraste(Color32::WHITE, Color32::BLACK);
    assert!((medido - 21.0).abs() < 0.01, "{medido}");
    assert!((tema::contraste(tema::TEXTO, tema::TEXTO) - 1.0).abs() < f32::EPSILON);
    assert!(
        (tema::contraste(tema::TEXTO, tema::FONDO) - tema::contraste(tema::FONDO, tema::TEXTO))
            .abs()
            < f32::EPSILON
    );
    // Gris medio #777777: luminancia 0,1845, contraste con el blanco 4,48 (por debajo de AA).
    let gris = tema::contraste(Color32::WHITE, Color32::from_gray(0x77));
    assert!((gris - 4.48).abs() < 0.01, "{gris}");
}

/// 3.11.0: el nombre elegido se pinta con el color de texto fuerte del tema, que es blanco y
/// distinto del texto normal, y tanto él como el texto normal de la fila elegida se leen sobre
/// su fondo con el contraste de WCAG 2.2 AA.
#[test]
fn el_texto_de_la_fila_elegida_se_lee_y_el_nombre_va_en_blanco() {
    use eframe::egui::{self, Color32};
    let contexto = egui::Context::default();
    tema::aplicar(&contexto);
    let visuales = &contexto.global_style().visuals;
    let fuerte = visuales.strong_text_color();
    assert_eq!(fuerte, Color32::WHITE);
    assert_ne!(fuerte, visuales.text_color());
    for (texto, color) in [("fuerte", fuerte), ("normal", visuales.text_color())] {
        let medido = tema::contraste(color, tema::SELECCION_DE_FILA);
        assert!(
            medido >= tema::CONTRASTE_MINIMO_DE_TEXTO,
            "texto {texto}: {medido}"
        );
    }
}

/// 3.11.0: la ruta ocupa lo que dejan libre las demás columnas, nunca menos que su mínimo.
#[test]
fn ancho_de_la_ruta_en_la_tabla_de_proyectos() {
    use tema::{ancho_de_la_ruta_en_la_tabla as ancho, ANCHO_MINIMO_DE_LA_RUTA_EN_LA_TABLA};
    assert!((ancho(900.0, 500.0) - 400.0).abs() < f32::EPSILON);
    assert!((ancho(900.0, 800.0) - ANCHO_MINIMO_DE_LA_RUTA_EN_LA_TABLA).abs() < f32::EPSILON);
    assert!((ancho(100.0, 500.0) - ANCHO_MINIMO_DE_LA_RUTA_EN_LA_TABLA).abs() < f32::EPSILON);
}

#[test]
fn color_de_cada_estado_del_agente() {
    use perfiles::EstadoDelAgente::{FaltaLaCuenta, Localizado, NoEncontrado, SinComprobar};
    assert_eq!(tema::color_de_estado(Localizado), tema::VERDE);
    assert_eq!(tema::color_de_estado(FaltaLaCuenta), tema::AMBAR);
    assert_eq!(tema::color_de_estado(NoEncontrado), tema::ROJO);
    assert_eq!(tema::color_de_estado(SinComprobar), tema::GRIS);
    let colores = [tema::VERDE, tema::AMBAR, tema::ROJO, tema::GRIS];
    for (posicion, color) in colores.iter().enumerate() {
        assert!(
            colores[posicion + 1..].iter().all(|otro| color != otro),
            "dos estados con el mismo color"
        );
    }
}

#[test]
fn el_ejecutable_fijado_se_expande_y_sin_ruta_no_hay() {
    let mut programator = perfil(HerramientaDelPerfil::Programator, 1);
    assert_eq!(
        perfiles::ejecutable_fijado(&programator, Some(Path::new("/h"))),
        None
    );
    programator.fijar_ejecutable("~/App/programator");
    assert_eq!(
        perfiles::ejecutable_fijado(&programator, Some(Path::new("/h"))),
        Some(Path::new("/h").join("App/programator"))
    );
}

#[test]
fn textos_del_estado_de_un_agente() {
    use perfiles::{CarpetaDelAgente, EstadoDelAgente};
    let programa = Disponibilidad::Disponible(PathBuf::from("/bin/x"));
    let carpeta = CarpetaDelAgente::new(PathBuf::from("/h/.c2"), true);
    let sin_carpeta = CarpetaDelAgente::new(PathBuf::from("/h/.c2"), false);
    assert_eq!(
        textos::estado_de_agente(EstadoDelAgente::Localizado, Some(&programa), Some(&carpeta)),
        format!(
            "Localizado · carpeta {} · programa {}",
            Path::new("/h/.c2").display(),
            Path::new("/bin/x").display()
        )
    );
    assert_eq!(
        textos::estado_de_agente(
            EstadoDelAgente::FaltaLaCuenta,
            Some(&Disponibilidad::SinCuenta(PathBuf::from("/h/.c2"))),
            Some(&sin_carpeta)
        ),
        format!(
            "Falta la cuenta · carpeta {} (no existe)",
            Path::new("/h/.c2").display()
        )
    );
    assert_eq!(
        textos::estado_de_agente(
            EstadoDelAgente::NoEncontrado,
            Some(&Disponibilidad::SinEjecutable),
            None
        ),
        "No encontrado"
    );
    assert_eq!(
        textos::estado_de_agente(
            EstadoDelAgente::SinComprobar,
            Some(&programa),
            Some(&carpeta)
        ),
        "Sin comprobar"
    );
}

#[test]
fn archivo_vigilado_segun_la_herramienta() {
    let vigilado = |p: &PerfilDeAgente| perfiles::archivo_vigilado(p);
    assert_eq!(
        vigilado(&perfil(HerramientaDelPerfil::Gemini, 1)),
        Some("AGENTS.md")
    );
    assert_eq!(
        vigilado(&perfil(HerramientaDelPerfil::Codex, 1)),
        Some("AGENTS.md")
    );
    assert_eq!(vigilado(&perfil(HerramientaDelPerfil::Claude, 1)), None);
    assert_eq!(
        vigilado(&perfil(HerramientaDelPerfil::Programator, 1)),
        None
    );
}

#[test]
fn aviso_solo_si_el_archivo_pasa_del_limite() {
    let gemini = perfil(HerramientaDelPerfil::Gemini, 1);
    assert_eq!(
        perfiles::aviso_de_tamano(&gemini, Some(40_123)).as_deref(),
        Some("AVISO: AGENTS.md mide 40.123 bytes y Gemini solo lee los primeros 24.000")
    );
    assert_eq!(perfiles::aviso_de_tamano(&gemini, Some(24_000)), None);
    assert_eq!(perfiles::aviso_de_tamano(&gemini, None), None);
    let codex = perfil(HerramientaDelPerfil::Codex, 1);
    assert_eq!(
        perfiles::aviso_de_tamano(&codex, Some(32_769)).as_deref(),
        Some("AVISO: AGENTS.md mide 32.769 bytes y Codex solo lee los primeros 32.768")
    );
    let claude = perfil(HerramientaDelPerfil::Claude, 1);
    assert_eq!(perfiles::aviso_de_tamano(&claude, Some(1_000_000)), None);
}

#[test]
fn el_limite_del_perfil_manda_sobre_el_de_su_tipo() {
    let codex = con_argumentos(
        HerramientaDelPerfil::Codex,
        &["-c", "project_doc_max_bytes=65536"],
    )
    .con_limite_de_instrucciones(65_536);
    assert_eq!(perfiles::aviso_de_tamano(&codex, Some(40_000)), None);
    assert_eq!(
        perfiles::aviso_de_tamano(&codex, Some(1_234_567)).as_deref(),
        Some("AVISO: AGENTS.md mide 1.234.567 bytes y Codex solo lee los primeros 65.536")
    );
}

#[test]
fn el_aviso_se_suma_al_estado() {
    assert_eq!(
        textos::con_aviso("Abierto", "AVISO: x"),
        "Abierto. AVISO: x"
    );
}

// Icono de la ventana.

/// Lado del icono de la 2.3.2, en píxeles.
const LADO_DEL_ICONO: u32 = 256;

#[test]
fn el_icono_incluido_se_decodifica_a_256_por_256_en_rgba() {
    let imagen =
        icono::decodificar(icono::ICONO_PNG).unwrap_or_else(|error| unreachable!("{error}"));
    assert_eq!(
        (imagen.width, imagen.height),
        (LADO_DEL_ICONO, LADO_DEL_ICONO)
    );
    assert_eq!(
        imagen.rgba.len(),
        (LADO_DEL_ICONO * LADO_DEL_ICONO * 4) as usize
    );
    assert!(imagen.rgba.iter().any(|&byte| byte != 0));
}

#[test]
fn unos_bytes_que_no_son_png_dan_error_y_no_panico() {
    assert!(icono::decodificar(b"no es un png").is_err());
    assert!(icono::decodificar(&icono::ICONO_PNG[..100]).is_err());
    assert!(icono::decodificar(&[]).is_err());
}

#[test]
fn el_aviso_de_programator_antiguo_sale_entero_y_sin_espacios_de_mas() {
    let Some(nueva) = nucleo::actualizaciones::Version::desde_etiqueta("v0.3.0") else {
        return assert_eq!("v0.3.0", "una versión válida");
    };
    let texto = textos::programator_anticuado(nueva);
    assert_eq!(
        texto,
        "la ruta de Programator apunta a una versión antigua; hay la 0.3.0: descárgala y cambia la ruta en la pestaña Agentes"
    );
    assert!(!texto.contains("  "), "{texto:?}");
}

/// La petición lleva la protección de las tareas de fondo del perfil: puesta si no dice nada y
/// quitada si el perfil la quita.
#[test]
fn peticion_lleva_la_proteccion_de_las_tareas_de_fondo_del_perfil() {
    let casa = Path::new("/home/u");
    let por_defecto = perfil(HerramientaDelPerfil::Claude, 1);
    assert!(
        perfiles::peticion(&por_defecto, "Uno", Path::new("/p/uno"), Some(casa))
            .proteger_tareas_de_fondo
    );
    let quitada = perfil(HerramientaDelPerfil::Claude, 2).con_tareas_de_fondo_protegidas(false);
    assert!(
        !perfiles::peticion(&quitada, "Uno", Path::new("/p/uno"), Some(casa))
            .proteger_tareas_de_fondo
    );
}
