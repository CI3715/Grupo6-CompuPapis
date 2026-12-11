# ADR 019: Estado de las resoluciones de conflictos

## Estado

Aceptada e implementada.

## Contexto

En la ADR 016 lo que hacíamos era marcar un conflicto de un gasto de grupo como resuelto con solo tener una resolución para ese gasto. El problema con esto es que podemos tener una resolución que apunta a una cuenta que no existe o que tiene una moneda distinta a la del gasto.

## Decisión

Lo que vamos a hacer ahora es ver si realmente se pudo aplicar la última resolución al fusionar los eventos y al consultar los conflictos que tenemos guardados. Si el gasto ya está en la cuenta que elegimos también damos el conflicto por resuelto, pero si no se puede aplicar la resolución mostramos el motivo y dejamos el conflicto pendiente.

Seguimos guardando los conflictos en SQLite aparte de los eventos del libro. Guardamos el motivo por el que ocurrió el conflicto y cuando vamos a consultarlo revisamos también por qué no se pudo aplicar la resolución, en caso de que pase.

## Alternativas

Podíamos seguir marcando los conflictos como resueltos con solo tener guardada una resolución, pero el problema es que eso no nos asegura que el gasto haya quedado en la cuenta que elegimos. También podíamos borrar las resoluciones que no se pueden aplicar, pero la idea es no borrar ni cambiar los eventos que ya tenemos guardados.

## Consecuencias

Podemos seguir leyendo los libros anteriores sin tener que cambiar sus eventos. Si recibimos una resolución válida y luego una que no se puede aplicar, nos quedamos con la última y el conflicto vuelve a quedar pendiente, ya si luego recibimos otra que sí se pueda aplicar, podemos resolver el conflicto sin tener que guardarlo otra vez.

Con esta ADR cambiamos lo que teníamos en la sección 5 de la [ADR 016](016-gastos-de-grupo-en-cuentas-distintas.md) sobre cuándo damos un conflicto por resuelto. Ver también [ADR 020](020-recuperacion-sincronizacion.md).