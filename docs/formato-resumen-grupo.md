# Exportación del resumen de un grupo

Desde la pantalla de un grupo podemos exportar sus datos a un archivo CSV. El archivo tiene los miembros, los gastos registrados, las partes de cada gasto y los balances que nos devuelve el servidor.

## Formato del archivo

- Codificación UTF-8 con BOM.
- Separador de columnas punto y coma (;).
- Los montos se escriben con punto decimal.
- Las fechas tienen el formato AAAA-MM-DD.
- Cada fila tiene las mismas columnas.

La columna tipo hace que se puedan distinguir los datos del grupo, los miembros, gastos, partes y balances.

En las filas de tipo parte_a_pagar, la columna usuario muestra quién tiene que pagar y pagar_a muestra a quién le toca recibir el dinero por ese gasto.

Las partes propias y las partes de monto cero no generan un pago. Los pagos se muestran por gasto, sin simplificar las deudas entre
los miembros ni registrar las liquidaciones.

## Privacidad

Para exportar debemos revisar el grupo en el servidor con una sesión activa.

El archivo no tiene datos de las cuentas personales, movimientos del libro personal, tasas ni credenciales de los miembros.

Si no elegimos una ruta, el archivo se guarda en la carpeta de informes de la aplicación.

Ademas, el archivo no está cifrado y no se sustituyen los archivos que ya estaban de antes. 