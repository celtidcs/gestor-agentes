//! Crea los archivos de .gestor/ que define el núcleo común y pasa los de la instancia 1 de antes
//! de la 3.10.0 a su nombre con número.
//! Solo crea lo que falta: nunca sobrescribe un archivo de .gestor/, porque cada uno pertenece a
//! un agente o recoge hechos que escriben los agentes.

use std::io;
use std::path::Path;

use super::archivos;
use super::informe::{InformeDeInicializacion, TipoDeCambio};
use crate::agentes::{IdentidadAgente, TipoAgente, CARPETA_CANAL, CARPETA_GESTOR};
use crate::plantillas::{self, EsqueletoGestor};
use crate::textos;

/// Asegura la estructura de .gestor/ para las identidades indicadas, en este orden: crea
/// estado.md y ordenes-del-director.md y, por cada identidad, su bandeja y los archivos de su
/// carpeta propia.
///
/// # Errors
///
/// Devuelve el primer error de disco; lo hecho hasta entonces queda en el informe.
pub fn asegurar(
    raiz: &Path,
    identidades: &[IdentidadAgente],
    informe: &mut InformeDeInicializacion,
) -> io::Result<()> {
    crear(
        raiz,
        &canal::contrato::ruta_relativa_del_estado(),
        &plantillas::esqueleto_gestor(EsqueletoGestor::Estado, None),
        informe,
    )?;
    crear(
        raiz,
        &format!("{CARPETA_GESTOR}/ordenes-del-director.md"),
        &plantillas::esqueleto_gestor(EsqueletoGestor::OrdenesDelDirector, None),
        informe,
    )?;

    for tipo in TipoAgente::TODOS {
        if let Ok(primera) = IdentidadAgente::new(tipo, 1) {
            renombrar_los_de_antes(raiz, &primera, informe);
        }
    }

    // Una identidad repetida no hace nada la segunda vez, porque crear() no toca lo que existe.
    for identidad in identidades {
        crear(
            raiz,
            &identidad.ruta_bandeja(),
            &plantillas::esqueleto_gestor(EsqueletoGestor::Bandeja, Some(identidad)),
            informe,
        )?;
        for esqueleto in EsqueletoGestor::DE_LA_CARPETA_PROPIA {
            crear(
                raiz,
                &format!(
                    "{}/{}",
                    identidad.ruta_carpeta_propia(),
                    esqueleto.nombre_archivo()
                ),
                &plantillas::esqueleto_gestor(esqueleto, Some(identidad)),
                informe,
            )?;
        }
    }
    Ok(())
}

/// Pasa la bandeja y la carpeta propia de la instancia 1 de antes de la 3.10.0 («claude.md» y
/// «claude/») a su nombre con número. Si ya existen las dos, no toca ninguna y lo avisa: los
/// agentes deciden qué conservar.
fn renombrar_los_de_antes(
    raiz: &Path,
    identidad: &IdentidadAgente,
    informe: &mut InformeDeInicializacion,
) {
    let Some(anterior) = identidad.identificador_anterior() else {
        return;
    };
    let pares = [
        (
            format!("{CARPETA_CANAL}/{anterior}.md"),
            identidad.ruta_bandeja(),
        ),
        (
            format!("{CARPETA_GESTOR}/{anterior}"),
            identidad.ruta_carpeta_propia(),
        ),
    ];
    for (antes, ahora) in pares {
        let origen = archivos::ruta(raiz, &antes);
        let destino = archivos::ruta(raiz, &ahora);
        if !origen.exists() {
            continue;
        }
        if destino.exists() {
            informe.anotar_aviso(textos::renombrado_imposible(&antes, &ahora));
            continue;
        }
        match std::fs::rename(&origen, &destino) {
            Ok(()) => informe.anotar_cambio(
                &ahora,
                TipoDeCambio::Renombrado,
                Some(textos::renombrado_desde(&antes)),
            ),
            Err(error) => informe.anotar_error(format!("{antes}: {error}")),
        }
    }
}

/// Crea un archivo si falta y lo anota.
fn crear(
    raiz: &Path,
    ruta_relativa: &str,
    contenido: &str,
    informe: &mut InformeDeInicializacion,
) -> io::Result<()> {
    if archivos::crear_si_no_existe(&archivos::ruta(raiz, ruta_relativa), contenido)? {
        informe.anotar_cambio(ruta_relativa, TipoDeCambio::Creado, None);
    }
    Ok(())
}
