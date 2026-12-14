let versionSesion = 0;

export function versionCacheSocial(): number {
  return versionSesion;
}

export function claveCacheGrupos(usuarioId: string, grupoId?: string): string {
  const base = `cuentas-claras:grupos:${usuarioId}`;
  return grupoId ? `${base}:detalle:${grupoId}` : base;
}

export function limpiarCacheSocial(obtenerAlmacen: () => Storage): void {
  versionSesion++;
  try {
    const almacen = obtenerAlmacen();
    const claves: string[] = [];
    for (let i = 0; i < almacen.length; i++) {
      const clave = almacen.key(i);
      if (clave?.startsWith("cuentas-claras:grupos:")) claves.push(clave);
    }
    for (const clave of claves) almacen.removeItem(clave);
  } catch {
    // La sesión debe poder cerrarse aunque el almacenamiento no esté disponible.
  }
}

export function guardarCacheSocial(
  obtenerAlmacen: () => Storage,
  clave: string,
  valor: unknown,
  version = versionSesion,
): void {
  if (version !== versionSesion) return;
  try {
    obtenerAlmacen().setItem(clave, JSON.stringify(valor));
  } catch {
    // La funcionalidad en línea sigue disponible si no se puede guardar la copia.
  }
}

export function leerCacheSocial<T>(
  obtenerAlmacen: () => Storage,
  clave: string,
): T | null {
  try {
    return JSON.parse(obtenerAlmacen().getItem(clave) ?? "null") as T | null;
  } catch {
    return null;
  }
}
