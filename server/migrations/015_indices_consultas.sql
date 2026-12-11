-- Sacamos las solicitudes enviadas que siguen pendientes
CREATE INDEX IF NOT EXISTS idx_solicitudes_emisor_pendientes
ON solicitudes_amistad(emisor_id, creada_en, id) WHERE estado = 'pendiente';

-- Hacemos lo mismo con las recibidas
CREATE INDEX IF NOT EXISTS idx_solicitudes_destinatario_pendientes
ON solicitudes_amistad(destinatario_id, creada_en, id) WHERE estado = 'pendiente';

-- Tambien podemos buscar una amistad por el segundo usuario
CREATE INDEX IF NOT EXISTS idx_amistades_usuario2 ON amistades(usuario2_id);

-- Para buscar los gastos del grupo por fecha
CREATE INDEX IF NOT EXISTS idx_gastos_grupo_fecha ON gastos(grupo_id, fecha_gasto, id);

-- Como ya tenemos el nuevo quitamos el anterior
DROP INDEX IF EXISTS idx_gastos_grupo;