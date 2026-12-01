//! Barreras del reloj: los modos --hasta-cambio y --persistente --desde-terminal toman la hora
//! y la espera de [`Tiempo`], como el persistente, y no del sistema. Con un reloj falso que solo
//! avanza al esperar, terminan sin esperar de verdad y en el número de pasadas que marca la hora
//! falsa.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, missing_docs)]

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use canal::identidad::Identidad;
use vigilante::ejecucion::{self, Contexto, Tiempo};
use vigilante::opciones;
use vigilante::procesos::{DatosDeProceso, Procesos};
use vigilante::puertos::{Espera, Reloj};

/// Hora falsa de partida, lejos de la real para que cualquier hora del sistema se note.
const HORA_FALSA_INICIAL: u64 = 1_000;
/// Lo que puede tardar de verdad una prueba que no espera: muy por debajo de una sola pasada real
/// de las que se piden.
const TOPE_REAL: Duration = Duration::from_secs(5);

static CONTADOR: AtomicU64 = AtomicU64::new(0);

/// Reloj falso compartido: la espera lo adelanta lo que se le pide y anota cada espera.
#[derive(Clone)]
struct TiempoFalso {
    hora: Rc<Cell<u64>>,
    esperas: Rc<RefCell<Vec<Duration>>>,
}

impl TiempoFalso {
    fn new() -> Self {
        Self {
            hora: Rc::new(Cell::new(HORA_FALSA_INICIAL)),
            esperas: Rc::new(RefCell::new(Vec::new())),
        }
    }

    fn esperas(&self) -> usize {
        self.esperas.borrow().len()
    }
}

impl Reloj for TiempoFalso {
    fn ahora(&self) -> u64 {
        self.hora.get()
    }
}

impl Espera for TiempoFalso {
    fn esperar(&self, duracion: Duration) {
        self.esperas.borrow_mut().push(duracion);
        self.hora.set(self.hora.get() + duracion.as_secs());
    }
}

/// Proyecto temporal con su canal; se borra al salir de ámbito.
struct Gestor {
    raiz: PathBuf,
}

impl Gestor {
    fn new() -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let numero = CONTADOR.fetch_add(1, Ordering::Relaxed);
        let raiz = std::env::temp_dir().join(format!(
            "gestor-tiempo-{}-{nanos}-{numero}",
            std::process::id()
        ));
        fs::create_dir_all(raiz.join(".gestor/canal")).unwrap();
        fs::write(raiz.join(".gestor/canal/estado.md"), "# Estado\n").unwrap();
        fs::write(
            raiz.join(".gestor/canal/claude2.md"),
            "# Bandeja de Claude 2\n",
        )
        .unwrap();
        Self { raiz }
    }

    fn contexto(&self) -> Contexto {
        Contexto {
            gestor: self.raiz.join(".gestor"),
            identidad: Identidad::leer("Claude 2").unwrap(),
        }
    }

    fn leer(&self, relativa: &str) -> Option<String> {
        fs::read_to_string(self.raiz.join(".gestor").join(relativa)).ok()
    }
}

impl Drop for Gestor {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.raiz);
    }
}

/// Tabla de procesos en la que el proceso `muere` deja de existir tras `consultas` consultas suyas.
#[derive(Default)]
struct Tabla {
    procesos: BTreeMap<u32, DatosDeProceso>,
    muere: Option<(u32, Cell<usize>)>,
}

impl Tabla {
    fn con(mut self, pid: u32, padre: Option<u32>, nombre: &str, arranque: u64) -> Self {
        self.procesos.insert(
            pid,
            DatosDeProceso {
                pid,
                padre,
                arranque,
                nombre: nombre.to_owned(),
                ejecutable: None,
            },
        );
        self
    }

    fn que_muere(mut self, pid: u32, consultas: usize) -> Self {
        self.muere = Some((pid, Cell::new(consultas)));
        self
    }
}

impl Procesos for Tabla {
    fn datos(&mut self, pid: u32) -> Option<DatosDeProceso> {
        if let Some((muere, quedan)) = &self.muere {
            if *muere == pid {
                if quedan.get() == 0 {
                    return None;
                }
                quedan.set(quedan.get() - 1);
            }
        }
        self.procesos.get(&pid).cloned()
    }
}

fn opciones_de(argumentos: &[&str]) -> opciones::Opciones {
    let argumentos: Vec<String> = argumentos.iter().map(|a| (*a).to_owned()).collect();
    opciones::interpretar(&argumentos).unwrap()
}

/// Deja hecha la primera pasada, para que --hasta-cambio tenga referencia.
fn primera_pasada(gestor: &Gestor, tiempo: &TiempoFalso) {
    let mut salida = Vec::new();
    let codigo = ejecucion::ejecutar_con_tiempo(
        &gestor.contexto(),
        &opciones_de(&["--una-vez"]),
        &mut Tabla::default(),
        Tiempo {
            reloj: tiempo,
            espera: tiempo,
        },
        &mut salida,
    );
    assert_eq!(codigo, 0);
}

#[test]
fn hasta_cambio_cuenta_su_vida_con_el_reloj_inyectado_y_espera_con_la_espera_inyectada() {
    let gestor = Gestor::new();
    let tiempo = TiempoFalso::new();
    primera_pasada(&gestor, &tiempo);
    let mut salida = Vec::new();
    let inicio = Instant::now();

    let codigo = ejecucion::ejecutar_con_tiempo(
        &gestor.contexto(),
        &opciones_de(&[
            "--hasta-cambio",
            "--vida-segundos",
            "30",
            "--intervalo-segundos",
            "10",
        ]),
        &mut Tabla::default(),
        Tiempo {
            reloj: &tiempo,
            espera: &tiempo,
        },
        &mut salida,
    );

    assert_eq!(codigo, 0);
    // 30 s de vida en pasadas de 10 s: tres esperas falsas y fin por tiempo a la hora falsa 1030.
    assert_eq!(*tiempo.esperas.borrow(), vec![Duration::from_secs(10); 3]);
    assert_eq!(tiempo.ahora(), HORA_FALSA_INICIAL + 30);
    assert!(
        String::from_utf8_lossy(&salida).contains("VIGILANTE: fin por tiempo; rearma"),
        "{}",
        String::from_utf8_lossy(&salida)
    );
    assert!(inicio.elapsed() < TOPE_REAL, "{:?}", inicio.elapsed());
}

#[test]
fn hasta_cambio_anota_su_sesion_con_la_hora_del_reloj_inyectado() {
    let gestor = Gestor::new();
    let tiempo = TiempoFalso::new();
    primera_pasada(&gestor, &tiempo);
    let propio = std::process::id();
    let mut procesos = Tabla::default()
        .con(propio, Some(900), "gestor-vigilante", 1)
        .con(900, Some(901), "bash", 2)
        .con(901, None, "claude", 77);
    let mut salida = Vec::new();

    let codigo = ejecucion::ejecutar_con_tiempo(
        &gestor.contexto(),
        &opciones_de(&["--hasta-cambio", "--vida-segundos", "1"]),
        &mut procesos,
        Tiempo {
            reloj: &tiempo,
            espera: &tiempo,
        },
        &mut salida,
    );

    assert_eq!(codigo, 0);
    let sesion = gestor
        .leer("claude2/vigilante/sesion.json")
        .expect("sesion.json escrito");
    assert!(
        sesion.contains(&format!("\"desde\":{HORA_FALSA_INICIAL}}}")),
        "{sesion}"
    );
}

#[test]
fn desde_terminal_espera_a_codex_con_la_espera_inyectada_hasta_que_se_cierra_la_terminal() {
    const TERMINAL: u32 = 4242;
    /// Consultas en que la terminal sigue viva: la de arranque y tres vueltas del bucle.
    const CONSULTAS_VIVA: usize = 4;
    let gestor = Gestor::new();
    let tiempo = TiempoFalso::new();
    let mut procesos = Tabla::default()
        .con(TERMINAL, None, "wt", 5)
        .que_muere(TERMINAL, CONSULTAS_VIVA);
    let mut salida = Vec::new();
    let inicio = Instant::now();

    let codigo = ejecucion::ejecutar_con_tiempo(
        &gestor.contexto(),
        &opciones_de(&[
            "--persistente",
            "--entrega",
            "codex",
            "--desde-terminal",
            "4242",
            "--intervalo-segundos",
            "7",
        ]),
        &mut procesos,
        Tiempo {
            reloj: &tiempo,
            espera: &tiempo,
        },
        &mut salida,
    );

    assert_eq!(codigo, 0);
    // Sin Codex en la terminal, una espera falsa de 7 s por vuelta mientras la terminal vive.
    assert_eq!(tiempo.esperas(), CONSULTAS_VIVA - 1);
    assert!(
        tiempo
            .esperas
            .borrow()
            .iter()
            .all(|d| *d == Duration::from_secs(7)),
        "{:?}",
        tiempo.esperas.borrow()
    );
    assert!(inicio.elapsed() < TOPE_REAL, "{:?}", inicio.elapsed());
}
