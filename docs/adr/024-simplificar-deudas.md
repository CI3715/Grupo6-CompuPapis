# ADR 024: Simplificación de deudas

## Estado

Implementada, pendiente de pruebas.

## Contexto

Cuando varias personas hacen gastos dentro de un grupo, puede pasar que tengan que hacerse varios pagos entre ellas para quedar al día, entonces la idea es buscar una forma de hacer menos pagos sin cambiar lo que le toca pagar o recibir a cada miembro.

## Decisión

Usamos los balances que ya nos devuelve el servidor cuando consultamos un grupo.

Primero separamos a los miembros que deben dinero de los que tienen que recibirlo. Luego buscamos conjuntos de miembros cuyos balances sumen 0, tal que podamos resolver sus deudas por separado.

Para grupos con 16 balances distintos de 0 buscamos el mayor numero de conjuntos que podemos formar.

Para grupos más grandes usamos una forma más sencilla de repartir los pagos, pero avisamos que no se comprobó si es la menor cantidad posible.

Todo esto se calcula en Rust. Desde React solo mostramos los pagos que nos devuelve.

## Alternativas

Podíamos usar el método de repartir los pagos entre deudores y acreedores para todos los grupos, pero no siempre nos el menor numero de pagos.

## Consecuencias

No necesitamos cambiar las tablas ni poner otros endpoints al servidor. Los pagos son sugerencias. No se registran liquidaciones ni se modifican los balances del grupo.
