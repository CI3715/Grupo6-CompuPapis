-- Antes solo se podian guardar monedas de 3 letras y no entraba USDT
ALTER TABLE grupos
ALTER COLUMN moneda TYPE VARCHAR(5),
ADD CONSTRAINT moneda_grupo_valida
CHECK (moneda COLLATE "C" ~ '^[A-Z]{3,5}$');

ALTER TABLE eventos_usuario
ALTER COLUMN moneda TYPE VARCHAR(5),
ADD CONSTRAINT moneda_evento_valida
CHECK (moneda COLLATE "C" ~ '^[A-Z]{3,5}$');