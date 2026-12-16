//! Ventana principal. Solo pinta el estado de [`Aplicacion`] y le pasa cada clic; las reglas
//! viven allí y los trabajos largos en el [`Trabajador`].

use eframe::egui::{self, Color32, RichText};
use nucleo::configuracion::HerramientaDelPerfil;
use nucleo::proyecto::papeles::Papel;

use crate::aplicacion::{Aplicacion, RespuestaDeDialogo};
use crate::aviso_de_version::{AvisosAlArrancar, VERSION_INSTALADA};
use crate::perfiles::CarpetaDelAgente;
use crate::tema;
use crate::textos;
use crate::trabajos::{Trabajador, Trabajo};

/// Pestaña visible.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pestana {
    Proyectos,
    Agentes,
    Instrucciones,
}

/// Lo que el usuario ha pedido en este fotograma. Se recoge mientras se pinta y se aplica al
/// final, para no cambiar el estado a mitad del dibujo.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Orden {
    Seleccionar(String),
    Quitar(String),
    Agregar,
    AbrirCon(usize),
    Borrar,
    CerrarDialogo(RespuestaDeDialogo),
    EditarRuta(usize, String),
    Examinar(usize),
    BusquedaAutomatica(usize),
    QuitarAgente(usize),
    GuardarRutas,
    BuscarDeNuevo,
    AnadirCuenta(HerramientaDelPerfil),
    ElegirPapel(Option<Papel>),
}

/// Ventana de Gestor Agentes.
pub struct Ventana {
    aplicacion: Aplicacion,
    trabajador: Trabajador,
    nucleo_comun: String,
    pestana: Pestana,
    /// Lo que llega, una vez, de las comprobaciones de versión del arranque.
    avisos: AvisosAlArrancar,
}

impl Ventana {
    /// Ventana sobre ese estado y ese hilo de trabajo. Encarga en seguida la detección de los
    /// agentes del equipo, que decide qué botones se muestran.
    #[must_use]
    pub fn new(aplicacion: Aplicacion, trabajador: Trabajador, nucleo_comun: String) -> Self {
        let mut ventana = Self {
            aplicacion,
            trabajador,
            nucleo_comun,
            pestana: Pestana::Proyectos,
            avisos: AvisosAlArrancar::ninguno(),
        };
        if let Some(trabajo) = ventana.aplicacion.detectar() {
            ventana.encargar(trabajo);
        }
        ventana
    }

    /// Recibe lo que den las comprobaciones de versión del arranque: el aviso de versión
    /// nueva, que se enseña con un diálogo, y la última versión de Programator.
    #[must_use]
    pub fn con_avisos(mut self, avisos: AvisosAlArrancar) -> Self {
        self.avisos = avisos;
        self
    }

    fn aplicar(&mut self, orden: Orden) {
        let trabajo = match orden {
            Orden::Seleccionar(ruta) => {
                self.aplicacion.seleccionar(&ruta);
                None
            }
            Orden::Quitar(ruta) => {
                self.aplicacion.quitar(&ruta);
                None
            }
            Orden::Agregar => self.aplicacion.pedir_carpeta(),
            Orden::AbrirCon(indice) => self.aplicacion.abrir_con(indice),
            Orden::Borrar => {
                self.aplicacion.pedir_borrado();
                None
            }
            Orden::CerrarDialogo(respuesta) => self.aplicacion.cerrar_dialogo(respuesta),
            Orden::EditarRuta(indice, ruta) => {
                self.aplicacion.editar_ruta(indice, ruta);
                None
            }
            Orden::Examinar(indice) => self.aplicacion.pedir_ejecutable(indice),
            Orden::BusquedaAutomatica(indice) => {
                self.aplicacion.busqueda_automatica(indice);
                None
            }
            Orden::QuitarAgente(indice) => {
                self.aplicacion.pedir_quitar_agente(indice);
                None
            }
            Orden::GuardarRutas => self.aplicacion.guardar_rutas(),
            Orden::BuscarDeNuevo => self.aplicacion.detectar(),
            Orden::AnadirCuenta(herramienta) => self.aplicacion.pedir_cuenta(herramienta),
            Orden::ElegirPapel(papel) => {
                self.aplicacion.elegir_papel(papel);
                None
            }
        };
        if let Some(trabajo) = trabajo {
            self.encargar(trabajo);
        }
    }

    fn encargar(&mut self, trabajo: Trabajo) {
        if self.trabajador.encargar(trabajo).is_err() {
            self.aplicacion.trabajador_perdido();
        }
    }

    fn encabezado(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(textos::TITULO)
                    .size(tema::TAMANO_ENCABEZADO)
                    .strong(),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(textos::version_visible(VERSION_INSTALADA))
                        .size(tema::TAMANO_PEQUENO)
                        .color(tema::TEXTO_APAGADO),
                );
            });
        });
        ui.add_space(tema::ESPACIO);
        ui.horizontal(|ui| {
            for (pestana, texto) in [
                (Pestana::Proyectos, textos::PESTANA_PROYECTOS),
                (Pestana::Agentes, textos::PESTANA_AGENTES),
                (Pestana::Instrucciones, textos::PESTANA_INSTRUCCIONES),
            ] {
                let elegida = self.pestana == pestana;
                let color = if elegida {
                    tema::TEXTO
                } else {
                    tema::TEXTO_SECUNDARIO
                };
                let rotulo = RichText::new(texto)
                    .size(tema::TAMANO_TEXTO)
                    .strong()
                    .color(color);
                if ui.selectable_label(elegida, rotulo).clicked() {
                    self.pestana = pestana;
                }
            }
        });
        ui.add_space(tema::ESPACIO);
    }

    fn proyectos(&self, ui: &mut egui::Ui, ordenes: &mut Vec<Orden>) {
        egui::Panel::bottom("acciones").show(ui, |ui| self.panel_de_acciones(ui, ordenes));
        egui::CentralPanel::default().show(ui, |ui| self.panel_de_la_tabla(ui, ordenes));
    }

    /// Panel de abajo: el equipo, el papel, los botones de cada agente, agregar y eliminar.
    fn panel_de_acciones(&self, ui: &mut egui::Ui, ordenes: &mut Vec<Orden>) {
        let edicion = self.aplicacion.edicion_activa();
        let acciones = self.aplicacion.acciones_activas();
        ui.add_space(tema::ESPACIO_GRANDE);
        if let Some(equipo) = self.aplicacion.equipo() {
            ui.label(
                RichText::new(equipo)
                    .size(tema::TAMANO_PEQUENO)
                    .color(tema::TEXTO_SECUNDARIO),
            );
            ui.add_space(tema::ESPACIO);
        }
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(textos::ETIQUETA_PAPEL)
                    .size(tema::TAMANO_PEQUENO)
                    .color(tema::TEXTO_SECUNDARIO),
            );
            let actual = self.aplicacion.papel();
            for (papel, texto) in [
                (None, textos::PAPEL_SIN_ELEGIR),
                (Some(Papel::Jefe), textos::PAPEL_JEFE),
                (Some(Papel::Ayudante), textos::PAPEL_AYUDANTE),
            ] {
                if ui
                    .add_enabled(acciones, egui::RadioButton::new(actual == papel, texto))
                    .clicked()
                {
                    ordenes.push(Orden::ElegirPapel(papel));
                }
            }
        });
        ui.add_space(tema::ESPACIO);
        ui.horizontal_wrapped(|ui| {
            if boton(ui, textos::BOTON_AGREGAR, tema::MORADO, edicion) {
                ordenes.push(Orden::Agregar);
            }
            let visibles = self.aplicacion.perfiles_visibles();
            for &indice in &visibles {
                let Some(perfil) = self.aplicacion.perfiles().get(indice) else {
                    continue;
                };
                let etiqueta = crate::perfiles::etiqueta(perfil);
                if boton(ui, &etiqueta, tema::color_de_perfil(indice), acciones) {
                    ordenes.push(Orden::AbrirCon(indice));
                }
            }
            if visibles.is_empty() {
                let aviso = if self.aplicacion.deteccion_terminada() {
                    textos::NINGUN_AGENTE
                } else {
                    textos::BUSCANDO_AGENTES
                };
                ui.label(
                    RichText::new(aviso)
                        .size(tema::TAMANO_PEQUENO)
                        .color(tema::TEXTO_SECUNDARIO),
                );
            }
            if boton(ui, textos::BOTON_ELIMINAR, tema::ROJO, acciones) {
                ordenes.push(Orden::Borrar);
            }
        });
    }

    /// Panel central: la tabla de proyectos.
    fn panel_de_la_tabla(&self, ui: &mut egui::Ui, ordenes: &mut Vec<Orden>) {
        let edicion = self.aplicacion.edicion_activa();
        let elegida = self.aplicacion.posicion_de_la_seleccion();
        egui::Frame::new().fill(tema::SUPERFICIE).show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            egui::ScrollArea::both().auto_shrink(false).show(ui, |ui| {
                let ancho_de_la_ruta = tema::ancho_de_la_ruta_en_la_tabla(
                    ui.available_width() - ui.spacing().scroll.bar_width,
                    self.ancho_sin_la_ruta(ui),
                );
                egui::Grid::new("proyectos")
                    .num_columns(textos::COLUMNAS.len() + tema::COLUMNAS_DE_ACCION_DE_PROYECTOS)
                    .with_row_color(move |fila, estilo| {
                        tema::color_de_fila_de_proyectos(
                            fila,
                            elegida,
                            estilo.visuals.faint_bg_color,
                        )
                    })
                    .spacing(tema::ESPACIADO_DE_TABLA)
                    .show(ui, |ui| self.tabla(ui, edicion, ancho_de_la_ruta, ordenes));
            });
        });
    }

    /// Ancho de las columnas de la tabla de proyectos que no son la ruta, con las separaciones
    /// entre todas las columnas: cada una mide lo que su texto más ancho, cabecera incluida.
    fn ancho_sin_la_ruta(&self, ui: &egui::Ui) -> f32 {
        let ancho = |texto: egui::WidgetText| {
            texto
                .into_galley(
                    ui,
                    Some(egui::TextWrapMode::Extend),
                    f32::INFINITY,
                    egui::TextStyle::Body,
                )
                .size()
                .x
        };
        let relleno_de_boton = 2.0 * ui.spacing().button_padding.x;
        let columna = |cabecera: &str, celdas: &mut dyn Iterator<Item = f32>| {
            celdas.fold(ancho(RichText::new(cabecera).strong().into()), f32::max)
        };
        let filas = self.aplicacion.filas();
        let [nombre, _, fecha, estado] = textos::COLUMNAS;
        let nombres = columna(
            nombre,
            &mut filas.iter().map(|fila| {
                ancho(
                    RichText::new(fila.registro.nombre())
                        .size(tema::TAMANO_TEXTO)
                        .into(),
                ) + relleno_de_boton
            }),
        );
        let fechas = columna(
            fecha,
            &mut filas
                .iter()
                .map(|fila| ancho(fila.fecha_visible.as_str().into())),
        );
        let estados = columna(
            estado,
            &mut filas.iter().map(|fila| ancho(fila.estado.texto().into())),
        );
        let quitar = ancho(
            RichText::new(textos::BOTON_QUITAR)
                .size(tema::TAMANO_PEQUENO)
                .strong()
                .into(),
        ) + relleno_de_boton;
        let separaciones = textos::COLUMNAS.len() as f32 * tema::ESPACIADO_DE_TABLA[0];
        nombres + fechas + estados + quitar + separaciones
    }

    fn tabla(
        &self,
        ui: &mut egui::Ui,
        edicion: bool,
        ancho_de_la_ruta: f32,
        ordenes: &mut Vec<Orden>,
    ) {
        for cabecera in textos::COLUMNAS {
            ui.label(
                RichText::new(cabecera)
                    .strong()
                    .color(tema::TEXTO_SECUNDARIO),
            );
        }
        ui.label("");
        ui.end_row();

        for fila in self.aplicacion.filas() {
            let ruta = fila.registro.ruta();
            let elegida = self.aplicacion.seleccion() == Some(ruta);
            let nombre = RichText::new(fila.registro.nombre()).size(tema::TAMANO_TEXTO);
            // strong() da el color de texto más fuerte del tema, no otra letra: el nombre elegido
            // se pinta en blanco.
            let nombre = if elegida { nombre.strong() } else { nombre };
            let pulsada = [
                nombre_que_elige(ui, elegida, nombre),
                ruta_que_elige(ui, ruta, ancho_de_la_ruta),
                celda_que_elige(ui, fila.fecha_visible.as_str()),
                celda_que_elige(ui, fila.estado.texto()),
            ];
            if pulsada.contains(&true) {
                ordenes.push(Orden::Seleccionar(ruta.to_owned()));
            }
            let quitar = egui::Button::new(
                RichText::new(textos::BOTON_QUITAR)
                    .size(tema::TAMANO_PEQUENO)
                    .strong()
                    .color(tema::FONDO),
            )
            .fill(tema::ROJO);
            if ui.add_enabled(edicion, quitar).clicked() {
                ordenes.push(Orden::Quitar(ruta.to_owned()));
            }
            ui.end_row();
        }
    }

    fn agentes(&self, ui: &mut egui::Ui, ordenes: &mut Vec<Orden>) {
        let edicion = self.aplicacion.edicion_activa();
        ui.label(
            RichText::new(textos::EXPLICACION_AGENTES)
                .size(tema::TAMANO_PEQUENO)
                .color(tema::TEXTO_SECUNDARIO),
        );
        ui.add_space(tema::ESPACIO);
        ui.horizontal(|ui| {
            let guardar = edicion && self.aplicacion.rutas_cambiadas();
            if boton(ui, textos::BOTON_GUARDAR_RUTAS, tema::MORADO, guardar) {
                ordenes.push(Orden::GuardarRutas);
            }
            if boton(ui, textos::BOTON_BUSCAR_DE_NUEVO, tema::VERDE, edicion) {
                ordenes.push(Orden::BuscarDeNuevo);
            }
            if boton(ui, textos::BOTON_CUENTA_CLAUDE, tema::VERDE, edicion) {
                ordenes.push(Orden::AnadirCuenta(HerramientaDelPerfil::Claude));
            }
            if boton(ui, textos::BOTON_CUENTA_CODEX, tema::VERDE, edicion) {
                ordenes.push(Orden::AnadirCuenta(HerramientaDelPerfil::Codex));
            }
            if self.aplicacion.buscando_agentes() {
                ui.spinner();
                ui.label(
                    RichText::new(textos::BUSCANDO_AGENTES)
                        .size(tema::TAMANO_PEQUENO)
                        .color(tema::TEXTO_SECUNDARIO),
                );
            }
        });
        ui.add_space(tema::ESPACIO);
        egui::Frame::new()
            .fill(tema::SUPERFICIE)
            .inner_margin(tema::MARGEN_INTERIOR)
            .show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                egui::ScrollArea::both().auto_shrink(false).show(ui, |ui| {
                    egui::Grid::new("agentes")
                        .num_columns(
                            textos::COLUMNAS_AGENTES.len() + tema::COLUMNAS_DE_ACCION_DE_AGENTES,
                        )
                        .striped(true)
                        .spacing(tema::ESPACIADO_DE_TABLA)
                        .show(ui, |ui| self.tabla_de_agentes(ui, edicion, ordenes));
                });
            });
    }

    fn tabla_de_agentes(&self, ui: &mut egui::Ui, edicion: bool, ordenes: &mut Vec<Orden>) {
        for cabecera in textos::COLUMNAS_AGENTES {
            ui.label(
                RichText::new(cabecera)
                    .strong()
                    .color(tema::TEXTO_SECUNDARIO),
            );
        }
        for _ in 0..tema::COLUMNAS_DE_ACCION_DE_AGENTES {
            ui.label("");
        }
        ui.end_row();

        for (indice, perfil) in self.aplicacion.perfiles().iter().enumerate() {
            let estado = self.aplicacion.estado_del_agente(indice);
            egui::Frame::new()
                .fill(tema::color_de_estado(estado))
                .inner_margin(tema::MARGEN_CELDA_DE_AGENTE)
                .corner_radius(tema::RADIO_CELDA_DE_AGENTE)
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(perfil.nombre())
                            .size(tema::TAMANO_TEXTO)
                            .strong()
                            .color(tema::FONDO),
                    );
                });
            let carpeta = self.aplicacion.carpeta_del_agente(indice);
            ui.label(textos::con_version(
                textos::estado_de_agente(estado, self.aplicacion.disponibilidad(indice), carpeta),
                carpeta.and_then(CarpetaDelAgente::version),
                self.aplicacion.version_mas_nueva(indice),
            ));
            let mut ruta = self.aplicacion.ruta_editada(indice).to_owned();
            let campo = egui::TextEdit::singleline(&mut ruta).desired_width(tema::ANCHO_RUTA);
            if ui.add_enabled(edicion, campo).changed() {
                ordenes.push(Orden::EditarRuta(indice, ruta));
            }
            if ui
                .add_enabled(edicion, egui::Button::new(textos::BOTON_EXAMINAR))
                .clicked()
            {
                ordenes.push(Orden::Examinar(indice));
            }
            if ui
                .add_enabled(
                    edicion,
                    egui::Button::new(textos::BOTON_BUSQUEDA_AUTOMATICA),
                )
                .clicked()
            {
                ordenes.push(Orden::BusquedaAutomatica(indice));
            }
            if ui
                .add_enabled(
                    edicion,
                    egui::Button::new(RichText::new(textos::BOTON_QUITAR_AGENTE).color(tema::ROJO)),
                )
                .clicked()
            {
                ordenes.push(Orden::QuitarAgente(indice));
            }
            ui.end_row();
        }
    }

    fn instrucciones(&self, ui: &mut egui::Ui) {
        ui.label(
            RichText::new(textos::EXPLICACION_NUCLEO)
                .size(tema::TAMANO_PEQUENO)
                .color(tema::TEXTO_SECUNDARIO),
        );
        ui.add_space(tema::ESPACIO_PEQUENO);
        egui::Frame::new()
            .fill(tema::SUPERFICIE)
            .inner_margin(tema::MARGEN_INTERIOR)
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        // Solo lectura: se pinta como texto seleccionable, no como campo editable.
                        ui.add(
                            egui::Label::new(
                                RichText::new(&self.nucleo_comun)
                                    .monospace()
                                    .size(tema::TAMANO_PEQUENO),
                            )
                            .selectable(true)
                            .wrap(),
                        );
                    });
            });
    }

    fn dialogo(&self, contexto: &egui::Context, ordenes: &mut Vec<Orden>) {
        let Some(dialogo) = self.aplicacion.dialogo() else {
            return;
        };
        let respuesta = egui::Modal::new(egui::Id::unique("dialogo")).show(contexto, |ui| {
            ui.set_width(tema::ANCHO_DIALOGO);
            ui.label(
                RichText::new(dialogo.titulo())
                    .strong()
                    .size(tema::TAMANO_TEXTO + tema::AUMENTO_DEL_TITULO),
            );
            ui.add_space(tema::ESPACIO_GRANDE);
            egui::ScrollArea::vertical()
                .max_height(tema::ALTO_MAXIMO_DIALOGO)
                .show(ui, |ui| {
                    ui.add(egui::Label::new(dialogo.texto()).selectable(true).wrap());
                });
            ui.add_space(tema::ESPACIO_MUY_GRANDE);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if dialogo.pide_confirmacion() {
                    if ui.button(textos::BOTON_NO).clicked() {
                        ordenes.push(Orden::CerrarDialogo(RespuestaDeDialogo::Cancelar));
                    }
                    if ui.button(textos::BOTON_SI).clicked() {
                        ordenes.push(Orden::CerrarDialogo(RespuestaDeDialogo::Aceptar));
                    }
                } else if ui.button(textos::BOTON_ACEPTAR).clicked() {
                    ordenes.push(Orden::CerrarDialogo(RespuestaDeDialogo::Aceptar));
                }
            });
        });
        // Escape o un clic fuera cierran el diálogo como «No» o «Aceptar»: nunca confirman un
        // borrado.
        if respuesta.should_close() && ordenes.is_empty() {
            ordenes.push(Orden::CerrarDialogo(if dialogo.pide_confirmacion() {
                RespuestaDeDialogo::Cancelar
            } else {
                RespuestaDeDialogo::Aceptar
            }));
        }
    }
}

/// Botón de color con texto oscuro, como los de la 2.3.2. Devuelve si se ha pulsado.
fn boton(ui: &mut egui::Ui, texto: &str, color: Color32, activo: bool) -> bool {
    // Desactivado, como en la 2.3.2: fondo #45475a y texto #6c7086.
    let (fondo, letra) = if activo {
        (color, tema::FONDO)
    } else {
        (tema::SUPERFICIE_ALTA, tema::TEXTO_APAGADO)
    };
    let rotulo = RichText::new(texto)
        .size(tema::TAMANO_TEXTO)
        .strong()
        .color(letra);
    let boton = egui::Button::new(rotulo)
        .fill(fondo)
        .corner_radius(tema::RADIO_DE_BOTON);
    ui.add_enabled(activo, boton).clicked()
}

/// Celda de texto de la tabla de proyectos que, al pulsarla, elige su fila (3.11.0). Su texto se
/// sigue pudiendo seleccionar arrastrando, para copiar una ruta. Devuelve si se ha pulsado.
fn celda_que_elige(ui: &mut egui::Ui, texto: &str) -> bool {
    ui.add(egui::Label::new(texto).sense(egui::Sense::click()))
        .clicked()
}

/// Nombre de una fila de la tabla de proyectos, que la elige al pulsarlo. El nombre elegido se
/// pinta con el mismo fondo que su fila; el cambio de fondo se queda en esta celda para que el
/// texto que se marca arrastrando conserve el fondo de selección general.
fn nombre_que_elige(ui: &mut egui::Ui, elegida: bool, nombre: RichText) -> bool {
    ui.scope(|ui| {
        ui.visuals_mut().selection.bg_fill = tema::SELECCION_DE_FILA;
        ui.selectable_label(elegida, nombre).clicked()
    })
    .inner
}

/// Ruta de una fila de la tabla de proyectos, que la elige al pulsarla. Se acorta con puntos
/// suspensivos a `ancho` para que las columnas siguientes quepan; con el puntero encima se ve
/// entera.
fn ruta_que_elige(ui: &mut egui::Ui, ruta: &str, ancho: f32) -> bool {
    ui.scope(|ui| {
        ui.set_max_width(ancho);
        ui.add(
            egui::Label::new(ruta)
                .truncate()
                .sense(egui::Sense::click()),
        )
        .clicked()
    })
    .inner
}

impl Ventana {
    /// Lo que se hace antes de pintar cada fotograma: entrega los avisos del arranque y recoge
    /// los resultados del hilo de trabajo. La llaman la ventana real y la inspección.
    pub fn recoger(&mut self) {
        self.avisos.entregar(&mut self.aplicacion);
        loop {
            match self.trabajador.recoger() {
                Ok(Some(resultado)) => self.aplicacion.terminar(resultado),
                Ok(None) => break,
                Err(_) => {
                    if self.aplicacion.ocupada() {
                        self.aplicacion.trabajador_perdido();
                    }
                    break;
                }
            }
        }
    }

    /// Pinta la ventana entera en `ui` y aplica lo que el usuario haya pedido. La llaman la
    /// ventana real y la inspección, que así ve exactamente lo mismo.
    pub fn dibujar(&mut self, ui: &mut egui::Ui) {
        let mut ordenes = Vec::new();
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(tema::FONDO)
                    .inner_margin(tema::MARGEN),
            )
            .show(ui, |ui| {
                egui::Panel::top("encabezado").show(ui, |ui| self.encabezado(ui));
                egui::Panel::bottom("estado").show(ui, |ui| {
                    ui.add_space(tema::ESPACIO_ENTRE_BOTONES);
                    ui.label(
                        RichText::new(self.aplicacion.texto_de_estado())
                            .size(tema::TAMANO_PEQUENO)
                            .color(tema::TEXTO_APAGADO),
                    );
                });
                egui::CentralPanel::default().show(ui, |ui| match self.pestana {
                    Pestana::Proyectos => self.proyectos(ui, &mut ordenes),
                    Pestana::Agentes => self.agentes(ui, &mut ordenes),
                    Pestana::Instrucciones => self.instrucciones(ui),
                });
            });
        self.dialogo(ui.ctx(), &mut ordenes);
        // Lo pedido cambia el estado después de pintar: sin otro fotograma, un diálogo recién
        // abierto o una fila recién elegida no se verían hasta el siguiente movimiento del ratón.
        if !ordenes.is_empty() {
            ui.ctx().request_repaint();
        }
        for orden in ordenes {
            self.aplicar(orden);
        }
    }

    /// El estado de la aplicación que pinta la ventana, para la inspección.
    #[must_use]
    pub const fn aplicacion(&self) -> &Aplicacion {
        &self.aplicacion
    }

    /// Nombre de la pestaña visible, para la inspección.
    #[must_use]
    pub const fn pestana_visible(&self) -> &'static str {
        match self.pestana {
            Pestana::Proyectos => "proyectos",
            Pestana::Agentes => "agentes",
            Pestana::Instrucciones => "instrucciones",
        }
    }
}

impl eframe::App for Ventana {
    fn logic(&mut self, _contexto: &egui::Context, _marco: &mut eframe::Frame) {
        self.recoger();
    }

    fn ui(&mut self, ui: &mut egui::Ui, _marco: &mut eframe::Frame) {
        self.dibujar(ui);
    }
}
