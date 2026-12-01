Resolución de problemas

Este documento recoge lo que suele salir mal al usar Gestor Agentes y qué hacer en cada caso. Está pensado para leerlo solo cuando algo no funciona. Cada apartado empieza por lo que ves en pantalla.


Windows dice que ha protegido mi equipo y no me deja abrir el programa

Es el aviso habitual de Windows ante un programa que no lleva firma digital de una empresa registrada en Microsoft. No significa que el archivo tenga nada malo, solo que Windows no conoce a quien lo hizo. En ese aviso azul, pulsa en Más información y después en Ejecutar de todas formas. Windows recordará tu decisión.


El programa tarda mucho en abrirse la primera vez

Es normal. El antivirus revisa entero un ejecutable nuevo la primera vez que se abre. Las siguientes veces arranca mucho más rápido.


El programa dice que el equipo no da OpenGL 2.0, o que egui_glow lo necesita, y no se abre

El programa dibuja su ventana con OpenGL, y en ese ordenador no hay OpenGL 2.0 o superior. Pasa sobre todo en máquinas virtuales, cuyo adaptador gráfico virtual no lo ofrece, y en ordenadores sin el controlador de su tarjeta gráfica.

En Windows el programa lo detecta y te pregunta si quieres abrir la Microsoft Store para instalar el arreglo, que es sencillo y gratuito: instala desde la Microsoft Store el complemento de Microsoft llamado OpenCL, OpenGL, and Vulkan Compatibility Pack, que añade OpenGL moderno a Windows. También se puede instalar desde PowerShell con esta orden:

winget install --id 9NQPSL29BFFF --source msstore

Después vuelve a abrir Gestor Agentes. Se ha comprobado en una máquina virtual de Hyper-V sin tarjeta gráfica: sin el complemento sale este mensaje, y con él la ventana se abre con normalidad. En un ordenador con tarjeta gráfica, lo primero es instalar o actualizar su controlador desde la página del fabricante.


Al arrancar dice que la configuración no es válida

La barra de estado dice Configuración no válida, seguido del motivo. Casi siempre es porque se ha editado a mano uno de los archivos de la carpeta datos, que está junto al ejecutable. La aplicación no lo sobrescribe, para no perder lo que hubieras escrito.

Abre el archivo que nombra el mensaje con un editor de texto, como el Bloc de notas, y busca el error. En perfiles-agentes.json suele ser una coma de más o de menos, una comilla sin cerrar, o un tipo de agente que no es Claude, Codex, Gemini ni Programator. En ajustes.json, el mensaje dice qué clave tiene un valor que no se admite: un cero en cualquiera de los tiempos o límites, o un RepositorioDeActualizaciones o un RepositorioDeProgramator que no tiene la forma propietario/nombre. Si no encuentras el error, cambia el nombre del archivo, por ejemplo añadiéndole .viejo al final, y la aplicación creará uno nuevo con los valores de serie: cuatro perfiles, que son Claude 1, Codex 1, Gemini 1 y Programator 1, a los que añade enseguida las demás cuentas de Claude Code y de Codex que encuentre en el equipo, y todos los ajustes con sus valores por defecto.


No aparece ningún botón para abrir

La barra de estado dice: No se ha encontrado ningún agente. Indica la ruta de sus programas en la pestaña Agentes. Significa que la aplicación no ha encontrado instalado ninguno de los agentes. La lista de proyectos funciona igual, pero sin un agente no hay nada que abrir. Instala al menos uno, como explica el Manual de uso en su apartado Cómo instalar cada agente, cierra Gestor Agentes y vuelve a abrirlo.


No aparece el botón de un agente

La aplicación solo muestra los botones de los agentes que encuentra. Mira la pestaña Agentes: dice, para cada uno, si se ha encontrado y dónde, si no se ha encontrado, o si falta la carpeta de su cuenta.

Si acabas de instalar el agente con Gestor Agentes abierto, ciérralo y vuelve a abrirlo. Los instaladores añaden su carpeta a las rutas de búsqueda del sistema, el PATH, pero un programa que ya estaba en marcha no se entera del cambio. El botón Buscar de nuevo no basta en ese caso, porque busca con las rutas que el programa tenía al arrancar. La excepción son codex y agy en Windows instalados con sus instaladores oficiales: como la aplicación mira siempre en sus carpetas, basta con pulsar Buscar de nuevo.

Si el agente está instalado en una carpeta donde la aplicación no mira, escribe su ruta en la pestaña Agentes, o búscala con Examinar, y pulsa Guardar rutas. En Windows, la aplicación mira primero en las carpetas de los instaladores oficiales: AppData\Local\Programs\OpenAI\Codex\bin para codex y AppData\Local\agy\bin para agy. Después mira, para todos, en la carpeta .local\bin de tu carpeta de usuario; en Linux, luego en /usr/local/bin y /usr/bin; y por último en todas las carpetas del PATH. En Windows acepta los programas terminados en .exe y en .cmd. Programator no se busca nunca: hay que escribir siempre su ruta.

Si el estado dice Falta la cuenta, el programa está pero no existe la carpeta de la cuenta de ese perfil de Claude Code o de Codex. Puede pasar con una segunda cuenta, como Claude 2, y también con la primera, si todavía no has abierto nunca la herramienta ni has iniciado sesión en ella. El Manual de uso explica cómo crearla, o cómo añadir una cuenta que vive en otra carpeta, en el apartado Dónde vive cada agente y cómo se nombran sus carpetas.

Para comprobar a mano si un agente está instalado, abre una ventana de PowerShell o una terminal nueva y escribe su nombre seguido de --version, por ejemplo codex --version. Si contesta con un número de versión, está instalado y en el PATH. Si el sistema no reconoce la orden, no lo está, o su carpeta no está en el PATH.


Codex aparece como no encontrado aunque tengo Codex instalado

Lo más probable es que tengas la aplicación de escritorio de Codex, la que se descarga de la Microsoft Store. Gestor Agentes abre la versión de terminal de Codex, que es otro programa. La aplicación de la Store lleva dentro un archivo codex.exe, pero no funciona por su cuenta en una terminal: si lo ejecutas, responde que no tiene un paquete local completo y que instales la versión de terminal. Instala Codex de terminal con el instalador oficial de OpenAI, como explica el Manual de uso, y después cierra y vuelve a abrir Gestor Agentes.


Codex instalado con npm en Windows

Gestor Agentes lee el lanzador codex.cmd que instala npm. Si reconoce el lanzador y encuentra Node y su guion, abre Node directamente. Así, caracteres como el ampersand, el signo de porcentaje y el acento circunflejo llegan intactos en la ruta del proyecto y los argumentos del perfil. Si el lanzador tiene otro formato o falta Node o el guion, la aplicación abre el archivo codex.cmd. En ese caso, cmd.exe puede volver a interpretar esos caracteres. Si esto te afecta, instala Codex con el instalador oficial de OpenAI, que proporciona codex.exe.


El agente se abre pero no hace nada hasta que le escribo

La aplicación manda a Claude Code, Codex y agy un primer mensaje que les pide hacer su arranque, así que deberían empezar solos. Si uno se queda quieto, lo más habitual es que esté esperando una respuesta a su propia pregunta de si confías en la carpeta, que algunas herramientas hacen la primera vez que se abren en un proyecto: contéstala y seguirá. Si aun así no arranca, escríbele que haga el arranque obligatorio de AGENTS.md. Si te pasa siempre con la misma herramienta, comprueba que esté al día, porque las versiones muy antiguas pueden no aceptar un mensaje al abrirse. Programator no recibe ese mensaje, porque trabaja de otra manera.


El agente me pregunta su papel cada vez que lo abro

El agente busca su papel en el estado del proyecto, en el apartado Papeles, y solo pregunta si no lo encuentra. Si te lo pregunta cada vez, es que no lo anotó después de tu respuesta, o que lo anotó con otro nombre. Pídele que lo escriba en ese apartado con su identidad, por ejemplo Claude 2, y que te lo confirme. También puedes elegirlo tú en la ventana antes de abrirlo, en la línea Papel del agente que abras, encima de los botones: la aplicación lo anota por él. Esa elección vale para una sola apertura.


Un agente no se entera de los mensajes de los demás

Cada agente se entera por su vigilante, el programa gestor-vigilante que la aplicación deja en la carpeta .gestor/vigilante del proyecto. Mira primero la línea del equipo: si junto al agente dice vigila, su vigilante está en marcha; si dice VIGILANTE CAÍDO, se cerró sin terminar bien; y si dice que tiene encargos sin RECIBIDO, le han llegado encargos que todavía no ha acusado.

Claude Code y agy dejan el vigilante en segundo plano, y este los despierta con el primer encargo para ellos; si han dejado de enterarse, es que no lo han vuelto a lanzar después de atender el último: pídeles que lo lancen otra vez. Para Codex, la aplicación deja el vigilante en marcha al abrir su terminal, Codex solo le anota su sesión al arrancar y el vigilante le entrega cada aviso dentro de ella. Si Codex no llegó a anotar su sesión, pídele que ejecute ./.gestor/vigilante/gestor-vigilante con la opción --anotar-hilo; si la línea del equipo dice VIGILANTE CAÍDO, cierra esa ventana de Codex y vuelve a abrirlo desde la aplicación, porque dentro de su entorno aislado Codex no puede volver a lanzarlo. Si no lo han conseguido, miran el canal al terminar cada paso y lo dicen en su bandeja; entonces, si están parados esperando, no se enterarán hasta que les escribas: basta con decirles que miren el canal.

Si la sesión del agente se abrió con una versión de Gestor Agentes anterior a la 3.6.0, sigue buscando el vigilante antiguo, que la aplicación ya ha retirado: ciérrala del todo y vuelve a abrir el agente desde la aplicación. Y si la preparación avisa de que no se ha encontrado gestor-vigilante junto a Gestor Agentes, falta ese programa en la carpeta de la aplicación: descarga de nuevo el paquete completo.

Recuerda también que un mensaje solo es un encargo si dice a quién va con la palabra Para, por ejemplo Para Codex 1, Para Codex o Para Claude 2 y Codex 1.


No aparece la línea del equipo al seleccionar un proyecto

La línea sale encima de los botones cuando el proyecto tiene estado del canal, es decir, cuando se ha abierto al menos una vez con esta versión y ya existe su archivo .gestor\canal\estado.md. Abre el proyecto con cualquier agente y vuelve a seleccionarlo. Si la línea dice Jefe sin asignar, ningún agente ha anotado todavía quién es el Jefe: el primero que arranque te lo preguntará.


La barra de estado o la ventana de preparación avisan de reservas, mutaciones vivas o apartados que faltan

Son avisos sobre el equipo de agentes del proyecto, no fallos de la aplicación. El Manual de uso explica cada uno en su apartado Los avisos y qué hacer con ellos. En resumen: lo que falte en el estado del proyecto lo añade la propia aplicación al prepararlo, y solo avisa si no ha podido escribir el archivo; las mutaciones vivas las tiene que restaurar el agente que las aplicó; y las reservas repetidas o de agentes que ya no están las ordena el Jefe del proyecto. Mientras no se arreglen, el aviso sale cada vez que abres el proyecto. Si no ha habido ningún error, no abre ventana: la barra de estado dice cuántos avisos hay y los agentes los leen en .gestor/avisos-de-preparacion.md.


Sale una ventana titulada Actualización disponible

La aplicación mira al arrancar si hay en GitHub una versión más nueva que la tuya, y te avisa si la hay. La ventana dice cuál es la nueva, cuál tienes y la dirección de la página donde se descarga. Descarga allí el paquete de tu sistema, descomprímelo y sustituye los dos programas, gestor-agentes y gestor-vigilante, y la carpeta documentacion, pero conserva tu carpeta datos, que guarda tu lista de proyectos y tus perfiles. La aplicación no descarga ni instala nada por su cuenta. Si no quieres que lo mire, abre datos\ajustes.json con un editor de texto y pon ComprobarActualizaciones en false.


Hay una versión nueva pero no me sale el aviso

El aviso solo sale si la aplicación consigue preguntar a GitHub. Si no hay conexión, si GitHub tarda en responder más de los segundos de TiempoMaximoActualizacionSegundos, que son cinco si no lo has cambiado en datos\ajustes.json, o si la respuesta no se entiende o trae una etiqueta que no tiene la forma X.Y.Z, como una versión previa del tipo v3.2.0-rc.1, no sale nada y la aplicación funciona igual. En todos esos casos la aplicación escribe el motivo en su salida de errores, en una línea con la fecha y la hora locales en formato ISO 8601, como 2026-11-23T16:30:00.0000000+01:00, seguida de Gestor Agentes, comprobación de versión nueva, de qué programa era la comprobación, Gestor Agentes o Programator, y su repositorio entre paréntesis, para que sepas cuál falló. En Linux la ves si abres la aplicación desde una terminal. En Windows la aplicación no tiene consola, así que esa línea solo se ve si la arrancas desde una terminal que recoja la salida de errores. Si sales a internet a través de un proxy, la aplicación usa el del sistema: el de las variables ALL_PROXY, HTTPS_PROXY o HTTP_PROXY, miradas por este orden, con las excepciones de NO_PROXY, y, en Windows, si no hay ninguna de esas variables, el de las opciones de internet. No lee archivos de configuración automática del proxy ni se identifica ante un proxy que pida usuario y contraseña de Windows, así que con uno de esos el aviso no saldrá. Comprueba también que ComprobarActualizaciones no esté en false en datos\ajustes.json. Siempre puedes ver tu versión arriba a la derecha de la ventana y compararla con la última publicada en la página del repositorio.


Al abrir Codex aparece el mensaje No active thread is available

Es un mensaje del propio Codex, no de Gestor Agentes. Puede salir la primera vez que Codex se abre en una carpeta. Codex funciona igual, puedes escribirle con normalidad, y el mensaje no vuelve a salir las siguientes veces. Para evitarlo, espera a que Codex termine de arrancar y conteste a su pregunta sobre si confías en la carpeta antes de escribirle nada.


Al pulsar un botón sale una ventana que dice que el agente no está instalado

El programa del agente estaba cuando arrancó Gestor Agentes, pero ya no está donde se encontró, por ejemplo porque se ha desinstalado o actualizado mientras tanto. Los archivos del proyecto se han preparado igualmente. Cierra y vuelve a abrir Gestor Agentes para que lo busque de nuevo, y mira la pestaña Agentes.


Al pulsar un botón sale una ventana titulada Perfil incompleto

Al perfil de ese agente le falta un dato imprescindible. Casi siempre es la ruta de Programator, que no se busca solo. Escríbela en la pestaña Agentes y pulsa Guardar rutas. La ventana dice también en qué archivo de la carpeta datos está el perfil, por si prefieres corregirlo a mano.


Al abrir Gemini la terminal dice que han aparecido varios proyectos de agy

La aplicación abre agy dentro del proyecto de Antigravity que tiene la carpeta del proyecto, para que no trabaje en otro, y si no hay ninguno le pide a agy que lo cree. Para saberlo lee los proyectos que Antigravity guarda en la carpeta .gemini/config/projects de tu carpeta personal. Si no los entiende, porque una versión nueva de agy los guarda de otra forma, abre agy con un proyecto nuevo y anota los que había; en la apertura siguiente, si ha aparecido exactamente uno, lo toma como el de esa carpeta. Si han aparecido varios, por ejemplo porque has creado otros proyectos en Antigravity entre medias, no adivina cuál es: vuelve a abrir uno nuevo y la terminal lo avisa. Si sabes cuál es el de la carpeta, escribe su id, que es el nombre de su archivo en .gemini/config/projects sin la extensión, en el archivo agy-proyecto.txt de la carpeta del agente, dentro de .gestor, y vuelve a pulsar el botón.


El agente dice que no está en la carpeta del proyecto y se para

Al arrancar, cada agente compara la carpeta en la que está con la del proyecto, que la aplicación le da en la variable GESTOR_PROYECTO. Si no coinciden, para sin leer ni escribir nada y te dice las dos rutas, para no trabajar en un proyecto ajeno. Cierra esa ventana y vuelve a abrir el agente desde la aplicación.


El agente dice que no lo ha lanzado Gestor Agentes

Un agente que abres por tu cuenta, sin la aplicación, no recibe identidad, así que no hace el arranque del equipo ni escribe en la carpeta .gestor, y solo atiende lo que le pidas. Si quieres que trabaje con los demás, ábrelo desde el botón de la aplicación.


Las instrucciones de un proyecto no incluyen las normas de mi equipo

El bloque de entorno de cada proyecto se copia del archivo CLAUDE.md, AGENTS.md o GEMINI.md de la carpeta superior más cercana que no sea de otro proyecto gestionado. Si el bloque dice que no se ha encontrado nada, crea un CLAUDE.md en la carpeta que contiene tus proyectos y vuelve a abrir el proyecto. Si se ha copiado otro archivo, es que hay uno más cerca del proyecto: el encabezado del bloque dice de cuál se ha copiado.


Al abrir un proyecto aparece una ventana con un informe

La ventana se titula Preparación, seguido del nombre del proyecto, y sale cuando la aplicación ha hecho algo que conviene que sepas. Tiene hasta tres apartados: Errores, Avisos y Cambios. Ninguno impide trabajar.

Si el informe habla de una copia exacta o de un archivo respaldado, AGENTS.md o CLAUDE.md contenían instrucciones de una versión anterior o texto escrito a mano. Encontrarás el original en la carpeta .gestor\respaldos del proyecto. Si la aplicación creó el archivo de instrucciones propio al preparar el proyecto, reunió en él las instrucciones anteriores bajo el título Instrucciones anteriores del proyecto. Para añadir reglas del proyecto, escribe en .gestor\instrucciones-del-proyecto.md.

Si el informe indica que se archivaron archivos de un sistema de trabajo anterior, como GEMINI.md o la memoria compartida, puedes consultar las copias en .gestor\archivo, en las rutas que indica el informe. Los agentes siguen las instrucciones del archivo propio del proyecto.

Si dice que una bandeja mide más de lo debido, es que el buzón de algún agente en .gestor\canal ha crecido sin limpiarse. El aviso dice qué archivo es, cuánto mide y el límite, que son 16.384 bytes si no lo has cambiado. Díselo a ese agente para que pase lo ya resuelto a su histórico. El aviso sale abras el agente que abras, porque es del proyecto, y deja de salir en cuanto la bandeja vuelve a su tamaño. Cuando va solo, sin ningún error ni ningún archivo respaldado, llevado al archivo o pasado al formato nuevo, este aviso no abre esta ventana: lo verás resumido en la barra de estado, y los agentes lo leen en .gestor/avisos-de-preparacion.md.

Si el informe dice que las marcas de un archivo de instrucciones anterior estaban dañadas, la aplicación conservó todo su contenido al crear el archivo propio del proyecto. Lo encontrarás como texto normal bajo el título Instrucciones anteriores del proyecto. Si vas a revisar ese texto, puedes consultar la copia exacta del archivo original.

Si dice que no se ha podido comprobar git, el proyecto se ha preparado igualmente, pero sin repositorio. Instala git y vuelve a abrir el proyecto.


La barra de estado dice AVISO y que AGENTS.md mide más de lo que lee el agente

Sale al abrir Codex o Gemini, que solo leen el principio de su archivo de instrucciones: Codex los primeros 32.768 bytes y Gemini los primeros 24.000. Significa que ese agente no verá el final de sus instrucciones, que es donde van las normas de tu equipo. Normalmente no pasa, porque la aplicación escribe AGENTS.md por debajo de esos tamaños. Si sale, acorta el CLAUDE.md de la carpeta que contiene tus proyectos, que es lo que se copia al final.


Git dice que la carpeta tiene un propietario dudoso

Ocurre con proyectos en algunas unidades, por ejemplo las de red, cuyo sistema de archivos no informa del propietario como git espera. La aplicación ya lo tiene en cuenta en sus propias órdenes, pero si quieres usar git a mano en esa carpeta, autorízala una vez. La orden es git config --global --add safe.directory, seguida de un espacio y la ruta de la carpeta.


Quiero abrir la aplicación de escritorio de Codex o de Antigravity

Gestor Agentes abre todos los agentes en una terminal: Codex con su programa codex y Gemini con agy. Las aplicaciones de escritorio se abren desde su propio acceso directo.


He copiado el programa a otro ordenador y la lista de proyectos está vacía

Se ha copiado la carpeta del programa sin el contenido de datos, que es donde viaja la configuración. Copia también esa carpeta desde el ordenador de origen. Si ese ordenador nuevo tenía Gestor Claude, la lista que ves es la suya, copiada la primera vez que abriste Gestor Agentes.


En Linux no se abre la ventana o dice que falta una biblioteca

La ventana necesita un escritorio gráfico, X11 o Wayland, con OpenGL. Si al ejecutarlo desde una terminal dice que no tiene permiso, dáselo una vez con chmod +x gestor-agentes. Si dice que falta una biblioteca, la orden ldd gestor-agentes muestra cuál; instálala con el gestor de paquetes de tu distribución.


La lista muestra mis proyectos pero al abrirlos dice que la carpeta no existe

Comprueba que las carpetas siguen existiendo en las rutas que muestra la columna Ruta. Pasa a menudo después de llevarte la carpeta datos a otro ordenador, o si has movido o renombrado una carpeta. Quita la entrada que ya no vale con el botón Quitar, que no borra nada del disco, y vuelve a añadir el proyecto desde donde esté ahora.


Un proyecto aparece como Sin configurar o Formato antiguo

No es un fallo. Sin configurar indica que el proyecto no tiene todavía archivos de instrucciones; Formato antiguo, que tiene instrucciones que no escribió esta versión, por ejemplo de una versión anterior o escritas a mano. Las dos cosas se arreglan solas la primera vez que lo abras con cualquier botón.


La barra de estado dice que el hilo de trabajo se ha detenido

La aplicación hace su trabajo pesado, como preparar un proyecto o buscar agentes, en segundo plano, para que la ventana no se congele. Si esa parte deja de responder, la barra lo dice y pide reiniciar la aplicación. Ciérrala y vuelve a abrirla. Tus datos no se pierden, porque se guardan en cuanto cambian.


Quiero desinstalar el programa

No hay nada que desinstalar. Basta con borrar la carpeta del programa; con ella se va tu configuración, que está en datos. Si piensas volver a usarlo, guarda antes una copia de esa carpeta. Nada de esto afecta a tus proyectos.
