-- Antes los montos solo podian tener 2 decimales
ALTER TABLE gastos
ALTER COLUMN monto TYPE NUMERIC,
ADD CONSTRAINT monto_valido
CHECK (monto >= 0 AND monto < 10000000000
       AND scale(monto) <= 8);

-- Hacemos lo mismo con la parte de cada persona
ALTER TABLE gasto_participantes
ALTER COLUMN monto_parte TYPE NUMERIC,
ADD CONSTRAINT parte_valida
CHECK (monto_parte >= 0 AND monto_parte < 10000000000
       AND scale(monto_parte) <= 8);

-- Asi no perdemos decimales al recibir los gastos del grupo
ALTER TABLE eventos_usuario
ALTER COLUMN monto_parte TYPE NUMERIC,
ADD CONSTRAINT parte_evento_valida
CHECK (monto_parte >= 0 AND monto_parte < 10000000000
       AND scale(monto_parte) <= 8);