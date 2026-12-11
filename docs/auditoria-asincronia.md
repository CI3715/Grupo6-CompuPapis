# Auditoría de ejecución de comandos Tauri

## Criterio

Tauri ejecuta los comandos síncronos en el hilo principal salvo que se marque `#[tauri::command(async)]`. El atributo despacha el trabajo al runtime asíncrono; no transforma SQLite (`rusqlite`) en E/S asíncrona ni reduce por sí mismo el tiempo de consulta. El repositorio compartido usa un `Mutex`, por lo que los accesos que lo necesitan siguen serializados. La alternativa para tareas bloqueantes largas es `spawn_blocking`, conservando de forma explícita la coordinación de acceso y el orden de escritura.

## Cambios y decisiones

- El registro y corrección de movimientos, la lista y detalle de cuentas, las consultas de movimientos, presupuestos e informes y el avance de presupuestos se despachan fuera del hilo principal. Se conserva el mismo repositorio compartido y los contratos de entrada y salida.
- La exportación e importación de respaldos, el diagnóstico, la comparación de períodos y la sincronización personal ya utilizan `spawn_blocking`. Su uso de clones del repositorio y transacciones SQLite debe seguir revisándose ante operaciones simultáneas.
- Los comandos que hacen operaciones pequeñas o todavía no han sido medidos permanecen como están; no se afirma que sean gratis ni que deban ejecutarse siempre en el hilo principal. Hay que medir sobre libros grandes antes de cambiar su planificación.
- Las consultas marcadas con `command(async)` siguen ejecutando trabajo bloqueante en un trabajador del runtime: bajo concurrencia alta pueden agotar trabajadores o esperar por el `Mutex`. Migrarlas a un grupo de tareas bloqueantes requiere mantener ese mismo bloqueo compartido y verificar escritura concurrente y cierre de aplicación.
- La mejora corresponde a capacidad de respuesta, no a un benchmark de menor latencia. Para evaluar rendimiento real se deben medir tiempos de extremo a extremo y paralelismo en equipos y libros representativos.

## Android y Git

La sincronización Git actual invoca el ejecutable `git` y Android no tiene implementado el almacén seguro para la frase de paso. La APK no ofrece actualmente este flujo. Una implementación futura necesita un adaptador de biblioteca con red y validación TLS, secretos protegidos por Android Keystore, soporte de reintentos y pruebas de convergencia y recuperación en un dispositivo Android; no basta con añadir una dependencia o instalar una aplicación externa de Git. Las credenciales no deben quedar en el libro, el destino, argumentos ni registros.
