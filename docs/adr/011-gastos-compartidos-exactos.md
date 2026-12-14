# ADR 011 - Gastos compartidos y división exacta

## Estado

Aceptada.

## Contexto

La entrega 6 requiere persistir gastos de grupo, repartir céntimos sin pérdida y calcular balances que sumen cero. Los datos financieros personales permanecen en el dispositivo.

## Decisión

Los grupos y gastos compartidos se almacenan en PostgreSQL. El cliente envía importes y porcentajes como texto decimal; el servidor valida la membresía y recalcula las partes con unidades enteras de la escala del reparto, distribuyendo el residuo en orden de nombre de usuario. Cada gasto y sus partes se guardan en una transacción; una consulta con instantánea coherente obtiene gastos y balances. La migración 011 registra la regla y la marca de residuo. Para datos anteriores, ambos campos quedan desconocidos cuando no pueden reconstruirse. Las migraciones 016 y 017 amplían los códigos a 3–5 letras y los importes a ocho decimales. Los porcentajes se admiten con hasta dos decimales, deben ser positivos para los participantes incluidos y sumar exactamente 100. El reparto usa como mínimo dos decimales y amplía la escala según los importes suministrados.

Las rutas requieren sesión. Solo un miembro aceptado puede consultar o registrar gastos; una persona ajena recibe la misma respuesta que ante un grupo inexistente. Las cuentas, saldos personales, movimientos y tasas no se envían al servidor.

## Alternativas consideradas

- Usar coma flotante: descartado por errores de precisión monetaria.
- Guardar las partes calculadas por el cliente: descartado porque el servidor debe validarlas y calcularlas.
- Inventar las marcas de residuos de datos históricos: descartado porque no se puede reconstruir su origen.

## Consecuencias

La confirmación y validación de gastos compartidos requiere conexión y PostgreSQL. Desde la entrega 7, el cliente puede guardar un gasto en una cola local mientras no hay conexión y reenviarlo posteriormente; ver [ADR 013](013-cola-gastos-idempotencia.md). Una división inválida no se guarda en el servidor; los datos históricos incoherentes impiden mostrar balances hasta corregirse. La vista previa del cliente no sustituye la validación del servidor.
