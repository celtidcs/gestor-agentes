//! Implementaciones reales de [`Servicios`] y [`Motor`], sobre el disco, el reloj, el núcleo y
//! el lanzador. Solo componen piezas que ya tienen sus propias pruebas.

use std::fs;
use std::path::{Path, PathBuf};

use jiff::tz::TimeZone;
use jiff::ZonedDateTime;
use lanzador::{
    EntornoReal, ErrorDeLanzamiento, Herramienta, PeticionDeLanzamiento, PlanDeLanzamiento, Sistema,
};
use nucleo::actualizaciones::Version;
use nucleo::agentes::IdentidadAgente;
use nucleo::ajustes::Ajustes;
use nucleo::configuracion::{
    Configuracion, ErrorDeConfiguracion, PerfilDeAgente, ProyectoRegistrado,
};
use nucleo::cuentas_de_agentes::{self, CuentaManual, CuentasDelEquipo};
use nucleo::git::{EjecutorDelSistema, ServicioGit};
use nucleo::migracion_de_claude::{
    self, DiscoReal, ErrorDeMigracion, MigracionHecha, RutasDeLaMigracion,
};
use nucleo::proyecto::estado::EstadoDelProyecto;
use nucleo::proyecto::informe::InformeDeInicializacion;
use nucleo::proyecto::inicializador::{
    self, ConfiguracionDeInstrucciones, InicializadorDeProyecto,
};
use nucleo::proyecto::localizador::LocalizadorDeInstrucciones;
use nucleo::proyecto::momento::{Reloj, RelojDelSistema};
use nucleo::proyecto::papeles::{self, Papel};
use nucleo::proyecto::revision_del_canal;
use nucleo::proyecto::vigilancia;
use nucleo::proyecto::vigilantes_anteriores::{self, ProcesoEnMarcha};
use nucleo::version_de_programa;
use vigilante::opciones::ProcesoMarcado;
use vigilante::procesos::{self, ProcesosDelSistema};

use crate::fecha;
use crate::textos;

/// Variable de entorno del proceso de Gestor. Es la única lectura del entorno real para las cuentas:
/// las piezas que deciden la reciben inyectada.
fn leer_variable_del_proceso(nombre: &str) -> Option<std::ffi::OsString> {
    std::env::var_os(nombre)
}

/// Carpeta personal del usuario, con la regla de la biblioteca de cuentas.
fn carpeta_personal_del_proceso() -> Option<PathBuf> {
    cuentas_de_agentes::carpeta_personal(leer_variable_del_proceso)
}

/// Servicios sobre la configuración de datos/ y el reloj del equipo.
pub struct ServiciosReales {
    configuracion: Configuracion,
}

impl ServiciosReales {
    /// Servicios sobre esa configuración.
    #[must_use]
    pub const fn new(configuracion: Configuracion) -> Self {
        Self { configuracion }
    }
}

impl crate::aplicacion::AlmacenDeConfiguracion for ServiciosReales {
    fn guardar_proyectos(
        &self,
        proyectos: &[ProyectoRegistrado],
    ) -> Result<(), ErrorDeConfiguracion> {
        self.configuracion.guardar_proyectos(proyectos)
    }
    fn guardar_perfiles(&self, perfiles: &[PerfilDeAgente]) -> Result<(), ErrorDeConfiguracion> {
        self.configuracion.guardar_perfiles(perfiles)
    }
    fn ruta_perfiles(&self) -> PathBuf {
        self.configuracion.ruta_perfiles()
    }
    fn cuentas_descartadas(
        &self,
    ) -> Result<Vec<nucleo::cuentas::CuentaDescartada>, ErrorDeConfiguracion> {
        self.configuracion.cargar_cuentas_descartadas()
    }
    fn guardar_cuentas_descartadas(
        &self,
        descartadas: &[nucleo::cuentas::CuentaDescartada],
    ) -> Result<(), ErrorDeConfiguracion> {
        self.configuracion.guardar_cuentas_descartadas(descartadas)
    }
}

impl crate::aplicacion::RelojDeInterfaz for ServiciosReales {
    fn ahora(&self) -> String {
        fecha::iso(&ZonedDateTime::now())
    }
    fn mostrar_fecha(&self, iso: &str) -> String {
        fecha::mostrar(iso, &TimeZone::system())
    }
}

impl crate::aplicacion::DiscoDeInterfaz for ServiciosReales {
    fn existe_carpeta(&self, carpeta: &Path) -> bool {
        carpeta.is_dir()
    }
    fn existe_archivo(&self, ruta: &Path) -> bool {
        ruta.is_file()
    }
    fn carpeta_personal(&self) -> Option<PathBuf> {
        carpeta_personal_del_proceso()
    }
}

impl crate::aplicacion::InspectorDeProyecto for ServiciosReales {
    fn estado_del_proyecto(&self, carpeta: &Path) -> EstadoDelProyecto {
        EstadoDelProyecto::de(carpeta)
    }
    fn equipo_del_proyecto(
        &self,
        carpeta: &Path,
    ) -> Option<(revision_del_canal::ResumenDelEquipo, jiff::civil::DateTime)> {
        let estado = fs::read_to_string(canal::contrato::ruta_del_estado(carpeta)).ok()?;
        let bandejas = inicializador::leer_bandejas(carpeta).unwrap_or_default();
        let mut resumen = revision_del_canal::resumir(&estado, &bandejas);
        resumen.vigilancia = vigilancia_del_equipo(carpeta, &bandejas);
        Some((resumen, ZonedDateTime::now().datetime()))
    }
}

/// Vigilancia de cada agente con bandeja: su vivo.json, comprobado contra los procesos del sistema,
/// y los encargos de su avisos.log posteriores a su último acuse.
fn vigilancia_del_equipo(
    carpeta: &Path,
    bandejas: &[revision_del_canal::Bandeja],
) -> Vec<vigilancia::VigilanciaDeAgente> {
    let mut procesos = ProcesosDelSistema::new();
    bandejas
        .iter()
        .filter_map(|bandeja| {
            let identificador = vigilancia::identificador_de_bandeja(&bandeja.nombre)?;
            let recuerdo = vigilancia::carpeta_del_recuerdo(carpeta, identificador);
            let vivo = fs::read_to_string(recuerdo.join(vigilancia::ARCHIVO_VIVO)).ok();
            let avisos = fs::read_to_string(recuerdo.join(vigilancia::ARCHIVO_DE_AVISOS)).ok();
            let datos = vigilancia::DatosDeVigilancia {
                identificador,
                vivo: vivo.as_deref(),
                avisos: avisos.as_deref(),
                ultimo_acuse: vigilancia::ultimo_acuse(&bandeja.texto)
                    .and_then(|hora| {
                        TimeZone::system()
                            .to_ambiguous_timestamp(hora)
                            .earlier()
                            .ok()
                    })
                    .map(|hora| hora.as_second()),
            };
            vigilancia::vigilancia_de_agente(&datos, &mut |anotado| {
                let marcado = ProcesoMarcado {
                    pid: anotado.pid,
                    arranque: anotado.arranque,
                };
                procesos::vivo(&mut procesos, marcado)
            })
        })
        .collect()
}

/// Motor real: selector de carpetas del sistema, inicializador del núcleo y lanzador.
pub struct MotorReal {
    configuracion: Configuracion,
    ajustes: Ajustes,
}

impl MotorReal {
    /// Motor que lee las instrucciones antiguas de esa configuración y usa esos ajustes.
    #[must_use]
    pub const fn new(configuracion: Configuracion, ajustes: Ajustes) -> Self {
        Self {
            configuracion,
            ajustes,
        }
    }
}

impl ConfiguracionDeInstrucciones for MotorReal {
    fn leer_instrucciones_antiguas(&self) -> Option<String> {
        self.configuracion.leer_instrucciones_antiguas()
    }

    fn carpeta_de_datos(&self) -> Option<PathBuf> {
        self.configuracion.carpeta_de_datos()
    }

    fn limite_de_latido_horas(&self) -> u64 {
        self.ajustes.limite_de_latido_horas()
    }

    fn limite_de_bandeja(&self) -> u64 {
        self.ajustes.limite_de_bandeja()
    }

    /// El gestor-vigilante que va junto al ejecutable de Gestor Agentes, en su paquete.
    fn ejecutable_del_vigilante(&self) -> Option<PathBuf> {
        let propio = std::env::current_exe().ok()?;
        Some(
            propio
                .parent()?
                .join(nucleo::proyecto::vigilante::nombre_del_ejecutable()),
        )
    }
}

impl crate::trabajos::SelectoresDeArchivo for MotorReal {
    fn elegir_carpeta(&self) -> Option<PathBuf> {
        rfd::FileDialog::new()
            .set_title(textos::TITULO_SELECTOR)
            .pick_folder()
    }
    fn elegir_ejecutable(&self) -> Option<PathBuf> {
        rfd::FileDialog::new()
            .set_title(textos::TITULO_SELECTOR_EJECUTABLE)
            .pick_file()
    }
    fn elegir_carpeta_de_cuenta(&self) -> Option<PathBuf> {
        rfd::FileDialog::new()
            .set_title(textos::TITULO_SELECTOR_CUENTA)
            .pick_folder()
    }
}

impl crate::trabajos::PreparadorDeProyecto for MotorReal {
    fn preparar(&self, raiz: &Path, identidad: Option<IdentidadAgente>) -> InformeDeInicializacion {
        let ejecutor = EjecutorDelSistema::con_tiempo_maximo(self.ajustes.tiempo_maximo_git());
        InicializadorDeProyecto::new(
            self,
            &LocalizadorDeInstrucciones,
            ServicioGit::new(&ejecutor),
            &RelojDelSistema,
        )
        .inicializar(raiz, identidad)
    }
    fn anotar_papel(&self, raiz: &Path, identidad: &str, papel: Papel) -> std::io::Result<bool> {
        papeles::anotar_en_disco(raiz, identidad, papel, RelojDelSistema.ahora())
    }
}

impl crate::trabajos::LanzadorDeAgentes for MotorReal {
    fn planificar(
        &self,
        peticion: &PeticionDeLanzamiento,
    ) -> Result<PlanDeLanzamiento, ErrorDeLanzamiento> {
        lanzador::planificar(peticion, Sistema::actual(), &EntornoReal)
    }
    fn detectar_ejecutable(
        &self,
        herramienta: Herramienta,
        ruta_fijada: Option<&Path>,
    ) -> Option<PathBuf> {
        lanzador::detectar_ejecutable(herramienta, ruta_fijada, Sistema::actual(), &EntornoReal)
    }
    /// La del recurso de versión del ejecutable, que solo llevan los de Windows; si no lo lleva,
    /// la que da el programa al preguntarle con --version (Linux).
    fn version_del_ejecutable(&self, ruta: &Path) -> Option<Version> {
        fs::read(ruta)
            .ok()
            .and_then(|bytes| version_de_programa::version_en_recurso(&bytes))
            .or_else(|| {
                version_de_programa::version_por_orden(
                    &EjecutorDelSistema::con_tiempo_maximo(
                        version_de_programa::PLAZO_DE_LA_VERSION,
                    ),
                    ruta,
                )
            })
    }
    fn ejecutar(&self, plan: &PlanDeLanzamiento) -> Result<(), ErrorDeLanzamiento> {
        lanzador::ejecutar(plan)
    }
}

impl crate::trabajos::DiscoDelMotor for MotorReal {
    fn carpeta_personal(&self) -> Option<PathBuf> {
        carpeta_personal_del_proceso()
    }
    fn existe_carpeta(&self, ruta: &Path) -> bool {
        ruta.is_dir()
    }
    fn borrar_carpeta(&self, ruta: &Path) -> std::io::Result<()> {
        fs::remove_dir_all(ruta)
    }
    fn tamano(&self, ruta: &Path) -> Option<u64> {
        fs::metadata(ruta).ok().map(|datos| datos.len())
    }
    fn cuentas_del_equipo(
        &self,
        carpeta_personal: &Path,
        manuales: &[CuentaManual],
    ) -> CuentasDelEquipo {
        let encontradas = cuentas_de_agentes::cuentas_del_equipo(
            carpeta_personal,
            leer_variable_del_proceso,
            manuales,
        );
        if let Some(fallo) = &encontradas.carpeta_personal_ilegible {
            // El registro de la aplicación es la salida de errores, como el resto de sus avisos
            // técnicos (ver aviso_de_version::registro_real).
            eprintln!(
                "{}",
                textos::registro_de_carpeta_personal_ilegible(
                    &fecha::iso(&ZonedDateTime::now()),
                    fallo
                )
            );
        }
        encontradas
    }
    fn migrar_estado_de_claude(
        &self,
        carpeta_personal: &Path,
    ) -> Result<Option<MigracionHecha>, ErrorDeMigracion> {
        let rutas = RutasDeLaMigracion::new(carpeta_personal, self.configuracion.carpeta());
        migracion_de_claude::migrar(rutas, &DiscoReal)
    }
    fn vigilantes_anteriores(&self, raiz: &Path) -> Vec<crate::trabajos::VigilanteAnterior> {
        let procesos = procesos_en_marcha();
        let copia_actual = fs::metadata(raiz.join(nucleo::proyecto::vigilante::ruta_relativa()))
            .and_then(|datos| datos.modified())
            .ok()
            .and_then(|momento| momento.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|desde| desde.as_secs());
        vigilantes_anteriores::anteriores(&procesos, raiz, copia_actual)
            .into_iter()
            .map(|(proceso, motivo)| crate::trabajos::VigilanteAnterior {
                proceso: proceso.clone(),
                motivo,
            })
            .collect()
    }
    fn cerrar_vigilante(&self, vigilante: &crate::trabajos::VigilanteAnterior) -> bool {
        let pid = sysinfo::Pid::from_u32(vigilante.proceso.pid);
        let mut sistema = sysinfo::System::new();
        sistema.refresh_processes_specifics(
            sysinfo::ProcessesToUpdate::Some(&[pid]),
            true,
            sysinfo::ProcessRefreshKind::nothing(),
        );
        // Solo si es el mismo proceso: el sistema puede haber dado su número a otro.
        sistema
            .process(pid)
            .filter(|proceso| proceso.start_time() == vigilante.proceso.arranque)
            .is_some_and(sysinfo::Process::kill)
    }
}

/// Procesos en marcha con su ejecutable, su carpeta de trabajo y su línea de órdenes, para
/// buscar entre ellos los vigilantes de una versión anterior.
fn procesos_en_marcha() -> Vec<ProcesoEnMarcha> {
    let mut sistema = sysinfo::System::new();
    sistema.refresh_processes_specifics(
        sysinfo::ProcessesToUpdate::All,
        true,
        sysinfo::ProcessRefreshKind::nothing()
            .with_exe(sysinfo::UpdateKind::Always)
            .with_cwd(sysinfo::UpdateKind::Always)
            .with_cmd(sysinfo::UpdateKind::Always),
    );
    sistema
        .processes()
        .iter()
        .map(|(pid, proceso)| ProcesoEnMarcha {
            pid: pid.as_u32(),
            arranque: proceso.start_time(),
            ejecutable: proceso.exe().map(PathBuf::from),
            carpeta: proceso.cwd().map(PathBuf::from),
            argumentos: proceso
                .cmd()
                .iter()
                .map(|argumento| argumento.to_string_lossy().into_owned())
                .collect(),
        })
        .collect()
}
