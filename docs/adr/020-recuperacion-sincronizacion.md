# ADR 020: Recuperación de sincronizaciones interrumpidas

## Estado

Aceptada e implementada.

## Contexto

Al sincronizar guardábamos los eventos y luego guardábamos por separado los lotes leídos y los ids de los eventos. El problema es que si la aplicación se cerraba entre esos pasos podía quedar una parte guardada y otra no. También podía quedar un lote propio escrito pero sin publicar.

## Decisión

Vamos a guardar los eventos que recibimos, los conflictos, los lotes leídos y los ids de esos lotes en una misma transacción de SQLite, para que asi, si llega a fallar alguna de esas cosas no se guarde ninguna.

Los lotes propios que aun no hemos publicado se conservan para volver a intentar la publicación, cuando se publican guardamos los marcadores junto a la fecha de la última sincronización exitosa. En el caso de Git recuperamos los lotes completos que quedaron en el clon antes de traer los cambios del remoto.

## Alternativas

Podíamos seguir guardando cada cosa por separado y volver a leer todos los lotes si fallaba algo, pero tendríamos que volver a revisar eventos que ya teníamos guardados.

## Consecuencias

Podemos volver a intentar la recepción y la publicación por separado. Si publicamos un lote pero falla SQLite, volvemos a revisar el lote que ya tenemos en vez de escribirlo de nuevo. Tampoco hace falta cambiar los eventos originales ni el formato de los respaldos y los lotes anteriores.

Esta ADR amplía la [ADR 015](015-libro-personal-sincronizado.md) y lo que hicimos con los conflictos en la [ADR 019](019-estado-resoluciones-conflictos.md). Ver también [ADR 028](028-concurrencia-sqlite.md).