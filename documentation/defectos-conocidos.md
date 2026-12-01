Defectos conocidos

Este documento recoge los fallos y los límites conocidos que todavía no se han corregido, con lo que se sabe de cada uno y cómo evitarlo. Cuando uno se resuelve se quita de aquí y se anota en changelog.md.


Codex en Windows muestra un aviso de PowerShell en cada orden

Dentro de su entorno aislado de Windows, cada orden de PowerShell que ejecuta Codex CLI empieza con el mensaje «Error al intentar realizar la operación InitializeDefaultDrives en el proveedor 'FileSystem'». Lo da el propio PowerShell al arrancar dentro de ese entorno, también sin perfil, y no impide a Codex leer, escribir ni usar la red: la orden se ejecuta igual. Es un fallo de Codex y de PowerShell, abierto en sus repositorios (https://github.com/openai/codex/issues/55004 y https://github.com/PowerShell/PowerShell/issues/28268), y ningún ajuste de Codex lo evita, así que la aplicación no lo puede quitar. El otro error que salía con él, el de la carga del perfil de PowerShell, ya no sale, porque la aplicación abre Codex sin shell de login.


Un agente cuya herramienta no le deja vigilar no recibe aviso de los mensajes nuevos

El vigilante del canal es el programa gestor-vigilante, que la aplicación deja en la carpeta .gestor/vigilante de cada proyecto. Claude Code y agy lo dejan en segundo plano con la opción --hasta-cambio, y el vigilante los despierta cuando hay un encargo para ellos o una mutación viva nueva; después de atenderlo lo vuelven a lanzar. Para Codex lo deja en marcha la aplicación al abrirlo, desde su terminal; Codex solo le anota su sesión al arrancar, con --anotar-hilo, y el vigilante le entrega cada aviso dentro de ella. Si la herramienta de un agente no le deja vigilar así, o no lo despierta, el agente usa el modo de una pasada, --una-vez, al terminar cada paso, y lo dice en su bandeja. Entonces, si está parado esperando, no se entera hasta que le escribes. Dile que mire el canal. En Claude Code hay además una red de seguridad: la aplicación le añade al proyecto un gancho que, cada vez que termina un turno, mira el canal y, si hay un encargo nuevo para él, no le deja terminar hasta que lo atienda. Solo actúa al final de un turno, así que no despierta a una sesión que ya está parada esperando. El panel del equipo ayuda a verlo: un agente sin la nota vigila junto a su latido no tiene en ese momento ningún vigilante en marcha.


La auditoría de dependencias avisa de tres bibliotecas sin mantenimiento

cargo audit da tres avisos de tipo sin mantenimiento, que no son vulnerabilidades: zbus_names, zvariant y zvariant_derive (RUSTSEC-2026-0370, RUSTSEC-2026-0371 y RUSTSEC-2026-0372). Sus autores las han integrado en zbus 6, pero llegan a la aplicación a través de la accesibilidad de la ventana en Linux, la biblioteca accesskit_unix, que en su versión 0.24.1, la última publicada, sigue pidiendo zbus 5. Quitar la accesibilidad solo en Linux no los elimina, porque Cargo.lock recoge las dependencias de todos los sistemas, así que se mantiene la accesibilidad en Windows y en Linux y los avisos se quedan hasta que accesskit pase a zbus 6. No afectan a lo que hace la aplicación.
