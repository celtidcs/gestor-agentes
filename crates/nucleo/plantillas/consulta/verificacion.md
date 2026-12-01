# Consulta: verificación, mutaciones y registros

Documento de consulta de `AGENTS.md`. Lo escribe Gestor Agentes en cada lanzamiento; no lo edites. Léelo entero antes de verificar, aplicar una mutación de control o entregar algo para verificar.

## 1. Las cuatro puertas

En su forma equivalente para el lenguaje del proyecto:
1. La suite de pruebas completa, en verde.
2. El linter al máximo nivel de exigencia razonable, sin un solo aviso.
3. El formateador, sin una sola diferencia.
4. La auditoría de dependencias, sin vulnerabilidades conocidas ni excepciones.

- Se pasan en todas las plataformas del proyecto (Windows y Linux, salvo que sea de una sola) antes de fijar cualquier candidato de entrega.
- Las ejecuta un agente o persona distinta de quien escribió el cambio. Si solo interviene un agente, verifica otro convocado para ello o el Director.

## 2. Ejecutar, romper y comparar

- Antes de afirmar que algo está roto o arreglado, ejecútalo. Leer código y opinar no es un hallazgo.
- Después rompe a propósito lo que vigila la prueba y comprueba que se pone en rojo.
- En una reescritura o refactorización, compara la salida de antes y la de después. Fija antes lo no determinista: identificadores aleatorios, marcas de tiempo, orden de tablas hash.
- Las listas de reglas son criterios de aceptación: se aplican ejecutando, no leyendo.
- Todo rojo o verde cita la ruta del registro de su ejecución. Sin ruta, es «No comprobado».
- La limpieza que hace un guion se comprueba ejecutándolo y mirando después lo que queda.

## 3. Barreras separadas

Las pruebas barrera viven en un archivo distinto del código que vigilan, para que sobrevivan si la implementación se daña o se revierte.

## 4. Mutaciones de control

1. Antes de aplicar una mutación, copia el archivo en `.gestor/respaldos/`.
2. Anótala en el apartado de mutaciones vivas de `estado.md` mientras siga aplicada.
3. Restáurala solo desde esa copia o con un parche inverso exacto. Con cambios sin confirmar de varios autores, `git checkout` está prohibido: destruye el trabajo ajeno.
4. Una mutación solo vale si compruebas que está aplicada (diferencia del archivo o compilación nueva) antes de leer el rojo.
5. Bórrala de mutaciones vivas al restaurar.

Cuántas y cómo:
- En las rondas intermedias de una versión, solo las mutaciones de lo que ha cambiado en esa ronda.
- Para cerrar la versión, todas, las de esta versión y las anteriores que sigan vigentes.
- Cada mutación se compila y se prueba solo en el módulo o paquete que la contiene (en Rust, `cargo test -p <crate>`), no en todo el proyecto.
- Una mutación que no compila no cuenta como roja: el guion la marca «NO COMPILA» y se sustituye por otra que compile y rompa lo mismo.
- Una mutación roja tiene que fallar en la prueba que vigila lo que rompe, no en otra cualquiera.
- Quien entrega cita el registro con la salida entera del lote de mutaciones del encargo: todas rojas, con el control sin mutar en verde.

Nadie corrige un rojo ajeno sin mirar antes las mutaciones vivas y la bandeja del dueño del archivo.

## 5. Calibrar las herramientas de medida

- Antes de creer un grep, un diff o cualquier medición, contrástalo con un caso de resultado conocido.
- Si la salida sorprende, la primera hipótesis es que la medición responde a otra pregunta.
- Las marcas se reconocen como líneas completas, nunca como subcadenas.

## 6. Registros que no se pueden inventar

- Toda verificación deja un registro en la carpeta del agente que verifica, con su suma sha256 publicada en el canal.
- El registro empieza con: nombre de la máquina, sistema (`uname` o la versión de Windows), fecha y hora, y lo que se verifica:
  - el commit, si ya existe, verificado sobre el objeto del commit (`git archive`), no sobre el árbol de trabajo; o
  - en una entrega congelada antes del commit, el commit base y la suma de la lista de la entrega, comprobada en la máquina con `sha256sum -c` o `Get-FileHash`.
- El registro termina con la fecha y hora de fin y una marca de fin. Sin ella, la ejecución se cortó y el registro no vale.
- Una cifra que no cuadra con el registro invalida la verificación entera.
- Cinco de cinco no es el cien por cien: di sobre cuántos casos has medido.

## 7. Qué consta en cada verificación

- Por cada orden: la orden literal, la hora de inicio y de fin, el código de salida y las líneas de resumen copiadas tal cual.
- Se ejecutan todos los criterios publicados, no solo las cuatro puertas. Lo que no se ejecuta se escribe «No comprobado».
- Nada de «sin discrepancias», «exactamente» ni «estricto» si ninguna prueba lo compara. Ningún valor esperado se copia de la salida de otro agente.
- Si el proyecto tiene varios manifiestos que no forman un workspace, las puertas se pasan entrando en la carpeta de cada uno: una orden en la raíz no los cubre.
- Windows y Linux son las máquinas virtuales de pruebas, nunca el equipo del Director. Antes y después, comprueba que no ha cambiado nada en la carpeta de compilación del equipo (por ejemplo, `find <carpeta> -newermt "<hora de inicio>"` vacío).
- Señales de alarma para quien acepta: cifras idénticas a las de otro agente, «en los N manifiestos» con una sola orden, registros sin nombre de máquina ni hora, criterios publicados que no aparecen en el acta, «local» o «Windows local» sin nombrar la máquina virtual, un commit «actualizado» (un commit no cambia: si hay otro, se nombra) y reservas ajenas que desaparecen de `estado.md`. Con una sola, se devuelve la verificación entera.

## 8. Al encargar y al aceptar el trabajo de otro agente

- Un encargo de verificación lleva por escrito sus criterios y lo que se exige al registro; no se da por sabido.
- Cada restricción del acta cita la frase literal de la norma de la que sale.
- Cada afirmación del acta cita el archivo de registro y la línea; la salida va entera, sin recortar.
- Todo cambio en una entrega lleva su suma nueva, y la verificación se repite sobre ella.
- Al aceptar, primero lo barato y mecánico: las sumas de los registros, el nombre de la máquina y las horas de cada uno, y que el equipo del Director no haya cambiado. Después, las líneas críticas (mutaciones, la otra plataforma, los criterios pesados) y dos o tres más al azar.

## 9. Al rechazar

Si rechazas por una trampa reproducible del proyecto o de su entorno, deja la regla preventiva como dice `.gestor/consulta/metodo.md`, apartado 3.
