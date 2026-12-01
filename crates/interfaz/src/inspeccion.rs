//! Modo de inspección: gobierna la ventana de Gestor Agentes sin abrirla, con la biblioteca
//! inspeccion-egui (norma de integración en bibliotecas/inspeccion-egui/documentacion/). Es el
//! único módulo que la usa.
//!
//! Se pide con `--inspeccion --carpeta <ruta>`. La inspección pinta la misma [`Ventana`] que la
//! aplicación normal, pero:
//! - su configuración (lista de proyectos, perfiles y ajustes) vive en una subcarpeta de la carpeta
//!   autorizada, nunca en la carpeta de datos de quien la ejecuta;
//! - los selectores de archivo no se abren: responden como si se hubieran cancelado, salvo que una
//!   acción propia haya fijado antes la respuesta, que tiene que estar dentro de la carpeta;
//! - preparar un proyecto, anotar un papel, migrar el estado de Claude, borrar una carpeta y lanzar
//!   un agente no se hacen: se anotan como simulados y se ven en el estado propio;
//! - no consulta versiones en GitHub.
//!
//! Lo que sí hace como la aplicación normal, porque solo lee: buscar los ejecutables y las cuentas
//! de los agentes, leer la versión de un ejecutable y leer el estado de los proyectos de la lista.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use eframe::egui;
use inspeccion_egui::{
    bucle, AplicacionInspeccionable, CarpetaConfinada, CodigoDeFallo, Fallo, Sesion,
    UltimoFotograma,
};
use lanzador::{ErrorDeLanzamiento, Herramienta, PeticionDeLanzamiento, PlanDeLanzamiento};
use nucleo::actualizaciones::Version;
use nucleo::agentes::IdentidadAgente;
use nucleo::ajustes::Ajustes;
use nucleo::configuracion::Configuracion;
use nucleo::cuentas_de_agentes::{CuentaManual, CuentasDelEquipo};
use nucleo::migracion_de_claude::{ErrorDeMigracion, MigracionHecha};
use nucleo::proyecto::informe::InformeDeInicializacion;
use nucleo::proyecto::papeles::Papel;
use serde_json::{json, Value};

use crate::aplicacion::Aplicacion;
use crate::sistema::{MotorReal, ServiciosReales};
use crate::tema;
use crate::trabajos::{
    DiscoDelMotor, LanzadorDeAgentes, PreparadorDeProyecto, SelectoresDeArchivo, Trabajador,
};
use crate::ventana::Ventana;

/// Argumento que pide el modo de inspección.
pub const ARGUMENTO_DE_INSPECCION: &str = "--inspeccion";

/// Argumento que precede a la carpeta autorizada.
pub const ARGUMENTO_DE_LA_CARPETA: &str = "--carpeta";

/// Subcarpeta de la carpeta autorizada donde la inspección guarda su configuración (N5.3).
pub const SUBCARPETA_DE_DATOS: &str = "datos-de-la-inspeccion";

/// Acción propia que fija la carpeta que devolverá el próximo selector de carpetas, con el campo
/// `"ruta"` de la petición, relativo a la carpeta autorizada; la carpeta tiene que existir.
pub const ACCION_RESPONDER_SELECTOR: &str = "responder_selector";

/// Acción propia que devuelve y vacía la lista de operaciones simuladas.
pub const ACCION_VACIAR_SIMULADAS: &str = "vaciar_simuladas";

/// Lo más que espera la sesión, antes de atender la primera petición, a que termine la detección
/// de agentes con la que arranca la ventana: el mismo tope que la biblioteca da para llegar al
/// reposo, `TIEMPO_MAXIMO_HASTA_EL_REPOSO_POR_DEFECTO`.
const ESPERA_MAXIMA_DEL_ARRANQUE: Duration =
    inspeccion_egui::TIEMPO_MAXIMO_HASTA_EL_REPOSO_POR_DEFECTO;

/// Cada cuánto mira si ya terminó la detección del arranque.
const CADENCIA_DEL_ARRANQUE: Duration = Duration::from_millis(10);

/// Código de salida de una sesión terminada con normalidad.
const SALIDA_CORRECTA: i32 = 0;

/// Código de salida cuando falla la lectura de la entrada o la escritura de la salida.
const SALIDA_FALLO_DE_ENTRADA_O_SALIDA: i32 = 1;

/// Código de salida cuando los argumentos o la carpeta no valen.
const SALIDA_ARGUMENTOS_NO_VALIDOS: i32 = 2;

/// Si los argumentos del proceso piden la inspección.
#[must_use]
pub fn pedida(argumentos: &[String]) -> bool {
    argumentos
        .iter()
        .any(|argumento| argumento == ARGUMENTO_DE_INSPECCION)
}

/// La carpeta autorizada que dicen los argumentos.
///
/// # Errors
///
/// `argumentos_no_validos` si falta la carpeta; los de [`CarpetaConfinada::nueva`] si no existe o
/// no es una carpeta.
pub fn carpeta_de(argumentos: &[String]) -> Result<CarpetaConfinada, Fallo> {
    let valor = argumentos
        .iter()
        .position(|argumento| argumento == ARGUMENTO_DE_LA_CARPETA)
        .and_then(|posicion| argumentos.get(posicion + 1))
        .ok_or_else(|| {
            Fallo::nuevo(CodigoDeFallo::ArgumentosNoValidos, "falta --carpeta <ruta>")
        })?;
    CarpetaConfinada::nueva(Path::new(valor))
}

/// Lo que comparten el adaptador y el motor de la inspección, que corre en el hilo de trabajo.
#[derive(Debug, Default)]
pub struct Simulacion {
    /// Respuesta del próximo selector de carpetas, si la ha fijado una acción propia.
    respuesta_del_selector: Option<PathBuf>,
    /// Operaciones que la aplicación normal haría y la inspección solo anota, en orden.
    simuladas: Vec<String>,
}

/// La simulación compartida.
pub type SimulacionCompartida = Arc<Mutex<Simulacion>>;

/// Bloquea la simulación aunque otro hilo haya muerto con ella tomada: solo guarda textos.
fn tomar(simulacion: &SimulacionCompartida) -> std::sync::MutexGuard<'_, Simulacion> {
    simulacion.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Motor de la inspección: lee como el real y simula todo lo que escribe, borra, lanza o abre un
/// diálogo.
pub struct MotorDeInspeccion<M> {
    /// El motor real, solo para lo que lee.
    real: M,
    simulacion: SimulacionCompartida,
}

impl<M> MotorDeInspeccion<M> {
    /// Motor sobre `real` que anota en `simulacion`.
    pub const fn new(real: M, simulacion: SimulacionCompartida) -> Self {
        Self { real, simulacion }
    }

    fn anotar(&self, operacion: String) {
        tomar(&self.simulacion).simuladas.push(operacion);
    }
}

impl<M> SelectoresDeArchivo for MotorDeInspeccion<M> {
    fn elegir_carpeta(&self) -> Option<PathBuf> {
        tomar(&self.simulacion).respuesta_del_selector.take()
    }
    fn elegir_ejecutable(&self) -> Option<PathBuf> {
        None
    }
    fn elegir_carpeta_de_cuenta(&self) -> Option<PathBuf> {
        None
    }
}

impl<M> PreparadorDeProyecto for MotorDeInspeccion<M> {
    fn preparar(&self, raiz: &Path, identidad: Option<IdentidadAgente>) -> InformeDeInicializacion {
        let quien = identidad.map(|i| i.nombre()).unwrap_or_default();
        self.anotar(format!("preparar {} {quien}", raiz.display()));
        InformeDeInicializacion::default()
    }
    fn anotar_papel(&self, raiz: &Path, identidad: &str, papel: Papel) -> std::io::Result<bool> {
        self.anotar(format!(
            "anotar_papel {} {identidad} {}",
            raiz.display(),
            papel.nombre()
        ));
        Ok(false)
    }
}

impl<M: LanzadorDeAgentes> LanzadorDeAgentes for MotorDeInspeccion<M> {
    fn planificar(
        &self,
        peticion: &PeticionDeLanzamiento,
    ) -> Result<PlanDeLanzamiento, ErrorDeLanzamiento> {
        self.real.planificar(peticion)
    }
    fn detectar_ejecutable(
        &self,
        herramienta: Herramienta,
        ruta: Option<&Path>,
    ) -> Option<PathBuf> {
        self.real.detectar_ejecutable(herramienta, ruta)
    }
    fn version_del_ejecutable(&self, ruta: &Path) -> Option<Version> {
        self.real.version_del_ejecutable(ruta)
    }
    fn ejecutar(&self, plan: &PlanDeLanzamiento) -> Result<(), ErrorDeLanzamiento> {
        self.anotar(format!("lanzar {}", plan.programa.display()));
        Ok(())
    }
}

impl<M: DiscoDelMotor> DiscoDelMotor for MotorDeInspeccion<M> {
    fn carpeta_personal(&self) -> Option<PathBuf> {
        self.real.carpeta_personal()
    }
    fn existe_carpeta(&self, ruta: &Path) -> bool {
        self.real.existe_carpeta(ruta)
    }
    fn borrar_carpeta(&self, ruta: &Path) -> std::io::Result<()> {
        self.anotar(format!("borrar {}", ruta.display()));
        Ok(())
    }
    fn tamano(&self, ruta: &Path) -> Option<u64> {
        self.real.tamano(ruta)
    }
    fn cuentas_del_equipo(&self, personal: &Path, manuales: &[CuentaManual]) -> CuentasDelEquipo {
        self.real.cuentas_del_equipo(personal, manuales)
    }
    fn migrar_estado_de_claude(
        &self,
        personal: &Path,
    ) -> Result<Option<MigracionHecha>, ErrorDeMigracion> {
        self.anotar(format!("migrar_estado_de_claude {}", personal.display()));
        Ok(None)
    }
}

/// Gestor Agentes visto por la inspección.
pub struct Adaptador {
    ventana: Ventana,
    simulacion: SimulacionCompartida,
    carpeta: CarpetaConfinada,
}

impl Adaptador {
    /// La ventana inspeccionada, para las pruebas.
    #[must_use]
    pub const fn ventana(&self) -> &Ventana {
        &self.ventana
    }

    /// Las operaciones simuladas hasta ahora.
    #[must_use]
    pub fn simuladas(&self) -> Vec<String> {
        tomar(&self.simulacion).simuladas.clone()
    }

    fn responder_selector(&self, datos: &Value) -> Result<Value, Fallo> {
        let relativa = datos
            .get("ruta")
            .and_then(Value::as_str)
            .ok_or_else(|| Fallo::nuevo(CodigoDeFallo::ArgumentosNoValidos, "falta «ruta»"))?;
        let carpeta = self.carpeta.archivo_existente(relativa)?;
        if !carpeta.is_dir() {
            return Err(Fallo::nuevo(
                CodigoDeFallo::ArgumentosNoValidos,
                format!("«{relativa}» no es una carpeta"),
            ));
        }
        tomar(&self.simulacion).respuesta_del_selector = Some(carpeta.clone());
        Ok(json!({ "carpeta": carpeta.display().to_string() }))
    }
}

impl AplicacionInspeccionable for Adaptador {
    fn fotograma(&mut self, ui: &mut egui::Ui) {
        self.ventana.recoger();
        self.ventana.dibujar(ui);
    }

    fn estado_propio(&self, _ultimo: &UltimoFotograma) -> Value {
        let aplicacion: &Aplicacion = self.ventana.aplicacion();
        let proyectos: Vec<&str> = aplicacion
            .filas()
            .iter()
            .map(|fila| fila.registro.ruta())
            .collect();
        json!({
            "pestana": self.ventana.pestana_visible(),
            "proyectos": proyectos,
            "seleccion": aplicacion.seleccion(),
            "estado": aplicacion.texto_de_estado(),
            "ocupada": aplicacion.ocupada(),
            "dialogo": aplicacion.dialogo().map(|dialogo| dialogo.titulo().to_owned()),
            "simuladas": self.simuladas(),
        })
    }

    fn accion_propia(&mut self, nombre: &str, datos: &Value) -> Option<Result<Value, Fallo>> {
        match nombre {
            ACCION_RESPONDER_SELECTOR => Some(self.responder_selector(datos)),
            ACCION_VACIAR_SIMULADAS => {
                let simuladas = std::mem::take(&mut tomar(&self.simulacion).simuladas);
                Some(Ok(json!({ "simuladas": simuladas })))
            }
            _ => None,
        }
    }

    fn trabajos_pendientes(&self) -> bool {
        self.ventana.aplicacion().ocupada()
    }
}

/// Una sesión de inspección de Gestor Agentes en `carpeta`, con su configuración en la
/// subcarpeta [`SUBCARPETA_DE_DATOS`] y el `motor` de lectura dado.
///
/// # Errors
///
/// Un `Fallo` de E/S si no se puede crear la subcarpeta de datos o el hilo de trabajo.
pub fn sesion_con<M: LanzadorDeAgentes + DiscoDelMotor + Send + 'static>(
    carpeta: CarpetaConfinada,
    motor: impl FnOnce(Configuracion) -> M,
) -> Result<Sesion<Adaptador>, Fallo> {
    let datos = carpeta.raiz().join(SUBCARPETA_DE_DATOS);
    std::fs::create_dir_all(&datos).map_err(|error| {
        Fallo::nuevo(
            CodigoDeFallo::ArgumentosNoValidos,
            format!("{}: {error}", datos.display()),
        )
    })?;
    let configuracion = Configuracion::new(datos);
    let aplicacion = Aplicacion::new(
        Box::new(ServiciosReales::new(configuracion.clone())),
        configuracion.cargar_proyectos(),
        configuracion.cargar_perfiles(),
    );
    let simulacion = SimulacionCompartida::default();
    let trabajador = Trabajador::arrancar(
        Box::new(MotorDeInspeccion::new(
            motor(configuracion),
            Arc::clone(&simulacion),
        )),
        Box::new(|| {}),
    )
    .map_err(|error| Fallo::nuevo(CodigoDeFallo::ArgumentosNoValidos, error.to_string()))?;
    let contexto = egui::Context::default();
    tema::aplicar(&contexto);
    let mut ventana = Ventana::new(aplicacion, trabajador, nucleo::plantillas::nucleo_comun());
    esperar_al_arranque(&mut ventana);
    Ok(Sesion::nueva(
        contexto,
        Adaptador {
            ventana,
            simulacion,
            carpeta: carpeta.clone(),
        },
        egui::vec2(tema::TAMANO_VENTANA[0], tema::TAMANO_VENTANA[1]),
        Some(carpeta),
    ))
}

/// Espera a que termine el trabajo con que arranca la ventana (la detección de agentes), para que
/// la primera petición no llegue con la aplicación ocupada, como no llegaría el primer clic de una
/// persona. Pasado [`ESPERA_MAXIMA_DEL_ARRANQUE`] sigue igual: el estado dirá «ocupada».
fn esperar_al_arranque(ventana: &mut Ventana) {
    let limite = Instant::now() + ESPERA_MAXIMA_DEL_ARRANQUE;
    ventana.recoger();
    while ventana.aplicacion().ocupada() && Instant::now() < limite {
        std::thread::sleep(CADENCIA_DEL_ARRANQUE);
        ventana.recoger();
    }
}

/// La sesión con el motor real de lectura.
///
/// # Errors
///
/// Los de [`sesion_con`].
pub fn sesion(carpeta: CarpetaConfinada) -> Result<Sesion<Adaptador>, Fallo> {
    sesion_con(carpeta, |configuracion| {
        MotorReal::new(configuracion, Ajustes::default())
    })
}

/// Atiende el protocolo por la entrada y la salida estándar hasta el final.
///
/// Devuelve el código de salida del proceso. Un fallo de arranque se describe en JSON por la
/// salida de errores.
#[must_use]
pub fn ejecutar(argumentos: &[String]) -> i32 {
    let mut sesion = match carpeta_de(argumentos).and_then(sesion) {
        Ok(sesion) => sesion,
        Err(fallo) => {
            eprintln!("{}", fallo.a_json());
            return SALIDA_ARGUMENTOS_NO_VALIDOS;
        }
    };
    let entrada = std::io::stdin().lock();
    let salida = std::io::stdout().lock();
    match bucle::atender(entrada, salida, &mut sesion) {
        Ok(()) => SALIDA_CORRECTA,
        Err(error) => {
            eprintln!("fallo de entrada o salida en la inspección: {error}");
            SALIDA_FALLO_DE_ENTRADA_O_SALIDA
        }
    }
}
