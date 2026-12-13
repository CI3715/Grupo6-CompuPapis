"use client";

import { RechazadoItem } from "@/app/ResolverConflictoGasto";
import type {
  EstadoConfigSyncPersonal,
  InformeSyncPersonal,
} from "@/lib/tipos";
import { formatearFechaHora } from "@/lib/utilidades";

interface SeccionEstadoSyncProps {
  estadoSync: EstadoConfigSyncPersonal | null;
  informeSync: InformeSyncPersonal | null;
  sincronizando: boolean;
  onSincronizarAhora: () => void;
  alCambiarLibro: () => Promise<void>;
}

export default function SeccionEstadoSync({
  estadoSync,
  informeSync,
  sincronizando,
  onSincronizarAhora,
  alCambiarLibro,
}: SeccionEstadoSyncProps) {
  return (
    <section className="form-card" aria-label="Estado de sincronización">
      <h2 className="form-title">Estado de sincronización</h2>
      <p className="form-subtitle">
        Se sincroniza automáticamente al abrir la aplicación si hay un destino
        configurado, y en cualquier momento con el botón.
      </p>

      <div className="profile-card-grid">
        <div>
          <span className="profile-item-label">Estado</span>
          <span className="profile-item-value">
            {estadoSync?.configurado
              ? `Configurado (${estadoSync.tipo === "git" ? "Git" : "Carpeta"})`
              : "Sin configurar"}
          </span>
        </div>
        <div>
          <span className="profile-item-label">Última sincronización</span>
          <span className="profile-item-value">
            {estadoSync?.ultimaSincronizacion
              ? formatearFechaHora(estadoSync.ultimaSincronizacion)
              : "Aún sin sincronizar"}
          </span>
        </div>
        <div>
          <span className="profile-item-label">Frase en llavero SO</span>
          <span className="profile-item-value">
            {estadoSync?.tieneFrase ? "Protegida" : "Pendiente"}
          </span>
        </div>
        <div>
          <span className="profile-item-label">ID de dispositivo</span>
          <span className="profile-item-value">
            {estadoSync?.dispositivoId ?? "—"}
          </span>
        </div>
      </div>

      {informeSync && (
        <div className="success-alert mt-sm" role="status">
          <strong>Último resultado:</strong> {informeSync.enviados} enviados,{" "}
          {informeSync.recibidos} recibidos
          {informeSync.yaExistian > 0
            ? `, ${informeSync.yaExistian} ya existían`
            : ""}
          , {informeSync.rechazados.length} rechazados.
          {informeSync.rechazados.length > 0 && (
            <div className="mt-sm">
              {informeSync.rechazados.map((r) => (
                <RechazadoItem
                  key={r.eventoId}
                  r={r}
                  etiqueta="Rechazado"
                  alResolver={alCambiarLibro}
                />
              ))}
            </div>
          )}
        </div>
      )}

      {!estadoSync?.configurado && (
        <p className="field-hint" role="status">
          Configura un destino y guarda la configuración para sincronizar tus
          dispositivos.
        </p>
      )}
      <div className="form-actions form-actions-spaced">
        <button
          type="button"
          className="btn btn-primary"
          disabled={!estadoSync?.configurado || sincronizando}
          onClick={onSincronizarAhora}
        >
          {sincronizando ? "Sincronizando…" : "Sincronizar ahora"}
        </button>
      </div>
    </section>
  );
}
