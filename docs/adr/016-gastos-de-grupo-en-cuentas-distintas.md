# ADR 016: Gastos de grupo elegidos en cuentas distintas

- **Estado**: Aceptada
- **Fecha**: 2026-11-30
- **Relacionados**: ADR 007, 011, 012, 013, 014 y 015; Especificación de Entrega 8 (el libro es un conjunto de eventos inmutables que se fusionan por identificador; un mismo identificador con contenido distinto se informa como conflicto).

## Contexto

Los gastos de grupo llegan del servidor como partes con un identificador propio (`evento_servidor_id`). Cada dispositivo las convierte en un evento local `GastoDeGrupoAplicado` que apunta a la cuenta personal elegida para el grupo. Esa elección vive solo en el dispositivo (ADR 012).

Hasta ahora el identificador del evento local se derivaba únicamente de `evento_servidor_id`. Si dos dispositivos con las mismas cuentas (por ejemplo, Efectivo y Banco) elegían cuentas distintas y descargaban la misma parte antes de sincronizar entre ellos, generaban eventos con el **mismo id y distinto contenido**. La fusión lo rechazaba, cada dispositivo conservaba su libro y los saldos no convergían.

Las reglas que no se pueden relajar: los eventos existentes son inmutables, no se borran, y un mismo id con contenido diferente se informa como conflicto (no se sobrescribe ni se ignora la diferencia).

## Decisión

### 1. El id del evento incluye la cuenta (prevención)

`id_evento_gasto_grupo(evento_servidor_id, cuenta_id)` (`app/crates/dominio/src/eventos.rs`) deriva el id con el prefijo `cuentas-claras:gasto-grupo-ev-cuenta` a partir de `"{cuenta_id}:{evento_servidor_id}"`. El `movimiento_id` sigue derivándose solo de `evento_servidor_id` (prefijo `cuentas-claras:gasto-grupo-mov`), así que es el mismo en todas las variantes.

- Misma cuenta en ambos dispositivos: mismo id y mismo contenido, es el mismo evento (caso que ya funcionaba).
- Cuentas distintas: ids distintos. La fusión acepta ambos eventos, sin conflicto.

Lo usan los dos caminos que crean el gasto: `aplicar_lote_cambios` (la cuenta ya está elegida) y `elegir_cuenta_grupo` (partes pendientes que se aplican al elegir cuenta).

### 2. La proyección aplica un gasto una sola vez

En `proyectar_libro` (`app/crates/dominio/src/proyeccion.rs`), para cada `evento_servidor_id` solo suma la primera variante en el orden determinista (momento, dispositivo, id). Las siguientes se omiten **únicamente** si son idénticas salvo `cuenta_id`; si difieren en cualquier otro campo, el libro se considera inconsistente (`error_libro`), de modo que una diferencia real nunca se oculta. Los eventos omitidos siguen en el libro: no se borran ni se modifican. Ambos dispositivos terminan con el mismo conjunto de eventos y los mismos saldos.

### 3. Evento de resolución `GastoDeGrupoCuentaResuelta`

Cuando el usuario decide a qué cuenta va un gasto, se registra un evento nuevo e inmutable:

```json
{"evento_servidor_id": "uuid-evento-servidor", "cuenta_id": "uuid-cuenta"}
```

- Id: UUID aleatorio (cada decisión es un evento propio; "A, luego B, luego A" no choca con el primero).
- `momento_registro`: posterior a todo lo que ya hay en el libro local (`momento_causal`), así que la última decisión gana sin ambigüedad.
- `dispositivo_origen`: el dispositivo que decide.
- Viaja por la fusión y la sincronización como cualquier otro evento, sin canal especial: el otro dispositivo la recibe en su siguiente sincronización.
- En la proyección se aplica **después de recorrer todos los eventos**, para no depender del orden de llegada. Gana la última resolución del gasto en el orden determinista y mueve el gasto de cuenta. Se ignora, sin romper el libro, si el gasto no existe, si la cuenta destino no existe, si la moneda no coincide o si el gasto ya está en esa cuenta. Si la última resolución no es válida no se aplica una anterior.

### 4. Operaciones del repositorio y comando

`resolver_cuenta_gasto_grupo(evento_servidor_id, cuenta_id)` (`sqlite/social_local/resoluciones.rs`) trabaja en una sola transacción `IMMEDIATE`: comprueba que la cuenta exista, que el gasto esté en el libro y que la moneda coincida, verifica que el libro con el evento nuevo siga proyectándose y solo entonces inserta. Si algo falla, el libro queda como estaba y se puede reintentar.

`resolver_conflicto_gasto_grupo(evento_id, cuenta_id)` hace lo mismo a partir del id del evento en conflicto (el que muestra el informe de fusión) y rechaza eventos que no son gastos de grupo. El comando Tauri `resolver_conflicto_gasto_grupo` es un envoltorio sobre esa operación.

### 5. Informe de fusión

`EventoRechazado` incluye ahora `tipo` y `resuelto`. Un conflicto sigue informándose como rechazado (el id sigue repetido con contenido distinto); `resuelto` es `true` si el libro contiene una resolución para ese gasto. Se calcula después de recorrer todo el lote, porque la resolución puede llegar junto con el evento en conflicto.

### 6. Partes pendientes

`elegir_cuenta_grupo` usa el mismo id con cuenta. Si el gasto ya está en el libro (por ejemplo, porque llegó por fusión desde otro dispositivo), **no** crea otra variante: la parte pendiente se da por atendida y la elección no se aplica a ese gasto. La inserción dejó de ser `INSERT OR IGNORE`, de modo que una carrera falla en voz alta en lugar de descartar la elección.

### 7. Libros que ya tienen el conflicto

Evitar conflictos nuevos no repara los existentes. En un libro con el conflicto, el evento con el mismo id y contenido distinto **no se reemplaza ni se borra**. La fusión lo sigue rechazando e informando. La solución es una resolución: el usuario elige la cuenta, se registra el evento nuevo y, al sincronizar, ambos dispositivos proyectan el gasto en esa cuenta y sus saldos convergen. Lo que no converge es el conjunto de eventos: cada libro conserva su propia variante del evento en conflicto. Esta limitación viene de la regla de inmutabilidad.

## Alternativas consideradas

- **Sobrescribir uno de los eventos o ignorar la diferencia**: viola la inmutabilidad y el requisito de informar el conflicto.
- **Mantener el id derivado solo del servidor y elegir la cuenta "ganadora" en la fusión**: la cuenta es una decisión local y no está en el evento del servidor; la fusión debería inventar una regla para un id que ya tiene dos contenidos.
- **Eventos de anulación o reemplazo del gasto original**: duplica el modelo de corrección existente y deja dos versiones activas hasta que ambos dispositivos las vean; la resolución por proyección es más simple.
- **Elegir siempre la cuenta por regla, sin permitir que el usuario decida**: sirve para evitar conflictos nuevos, pero no repara los libros existentes ni deja cambiar la cuenta.

## Consecuencias

- **Positivas**: los dispositivos convergen en eventos y saldos sin intervención del usuario cuando eligieron cuentas distintas; el gasto se aplica una sola vez; la decisión del usuario queda en el historial y se comunica por la sincronización normal; todo es transaccional.
- **La cuenta final puede no ser la que el usuario eligió en su dispositivo**: gana la variante que va primero en el orden determinista. Para cambiarla hay que registrar una resolución.
- **Compatibilidad**: las versiones anteriores de la aplicación rechazan los tipos de evento desconocidos (`datos_evento_validos` y `proyectar_libro` devuelven error) y no admiten dos variantes con el mismo `movimiento_id`. Hay que actualizar **todos** los dispositivos antes de seguir sincronizando.
- **Evento de resolución sin efecto**: si apunta a una cuenta o gasto que no existe en un libro, esa resolución no hace nada en ese libro. No lo rompe.

### Pendiente o no cubierto

- La interfaz solo ofrece «Resolver» sobre los eventos que el informe de fusión muestra como rechazados. No hay pantalla para cambiar la cuenta de un gasto de grupo ya aplicado que no tenga conflicto.
- El comando Tauri `resolver_conflicto_gasto_grupo` no tiene prueba automatizada propia; sí la tienen las operaciones del repositorio y la proyección.
- La comprobación visual con dos instalaciones y Git remoto está descrita en `docs/entrega-8-verificacion.md` y debe registrarse allí cuando se ejecute.
- Persisten dos implementaciones de gastos de grupo (ver ADR 005, estado de implementación).

## Dónde está en el código

| Responsabilidad | Ubicación |
| --- | --- |
| Datos de la resolución, `id_evento_gasto_grupo`, `EventoRechazado` | `app/crates/dominio/src/eventos.rs` |
| Validación del tipo y proyección (una aplicación por gasto, resoluciones) | `app/crates/dominio/src/proyeccion.rs` |
| Marca `resuelto` en el informe | `app/crates/aplicacion/src/fusion_eventos.rs` (`preparar_fusion`) |
| Creación del gasto | `app/src-tauri/src/infraestructura/sqlite/social_local.rs` |
| Operaciones de resolución | `app/src-tauri/src/infraestructura/sqlite/social_local/resoluciones.rs` |
| Comando Tauri | `app/src-tauri/src/lib.rs` |
| Interfaz | `app/app/ResolverConflictoGasto.tsx`, `app/app/respaldo.tsx` |
| Pruebas | `app/src-tauri/src/pruebas/respaldo_y_sincronizacion/fusion.rs` |
