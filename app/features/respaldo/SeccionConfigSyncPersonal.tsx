"use client";

import CampoSecreto from "@/components/ui/CampoSecreto";

import type {
  ErrorDominio,
  EstadoConfigSyncPersonal,
  TipoDestinoSync,
} from "@/lib/tipos";

interface SeccionConfigSyncPersonalProps {
  estadoSync: EstadoConfigSyncPersonal | null;
  tipoDestino: TipoDestinoSync;
  destino: string;
  ramaGit: string;
  usuarioGit: string;
  credencialGit: string;
  fraseSync: string;
  guardandoConfig: boolean;
  errorSync: ErrorDominio | null;
  avisoConfig: string;
  onCambiarTipoDestino: (tipo: TipoDestinoSync) => void;
  onCambiarDestino: (valor: string) => void;
  onCambiarRamaGit: (valor: string) => void;
  onCambiarUsuarioGit: (valor: string) => void;
  onCambiarCredencialGit: (valor: string) => void;
  onCambiarFraseSync: (valor: string) => void;
  onQuitarDestino: () => void;
  onGuardarConfig: (e: React.FormEvent) => void;
}

export default function SeccionConfigSyncPersonal({
  estadoSync,
  tipoDestino,
  destino,
  ramaGit,
  usuarioGit,
  credencialGit,
  fraseSync,
  guardandoConfig,
  errorSync,
  avisoConfig,
  onCambiarTipoDestino,
  onCambiarDestino,
  onCambiarRamaGit,
  onCambiarUsuarioGit,
  onCambiarCredencialGit,
  onCambiarFraseSync,
  onQuitarDestino,
  onGuardarConfig,
}: SeccionConfigSyncPersonalProps) {
  return (
    <section
      className="form-card"
      aria-label="Configurar destino de sincronización"
    >
      <h2 className="form-title">Destino de sincronización</h2>
      <p className="form-subtitle">
        Cada dispositivo escribe lotes cifrados únicamente en su propia carpeta.
        La frase y credenciales de Git se guardan en el almacén de secretos del
        sistema operativo.
      </p>

      <div className="auth-tabs" role="radiogroup" aria-label="Tipo de destino">
        <button
          type="button"
          className={`auth-tab ${tipoDestino === "carpeta" ? "active" : ""}`}
          onClick={() => onCambiarTipoDestino("carpeta")}
        >
          Carpeta compartida
        </button>
        <button
          type="button"
          className={`auth-tab ${tipoDestino === "git" ? "active" : ""}`}
          onClick={() => onCambiarTipoDestino("git")}
        >
          Repositorio Git
        </button>
      </div>

      {errorSync && (
        <div className="error-alert" role="alert">
          <div className="error-alert-body">
            <strong aria-hidden="true">!</strong>
            <span>{errorSync.mensaje}</span>
          </div>
        </div>
      )}

      {avisoConfig && (
        <div className="success-alert" role="status">
          {avisoConfig}
        </div>
      )}

      <form onSubmit={onGuardarConfig} noValidate>
        <div className="form-group">
          <label className="form-label" htmlFor="sync-destino">
            {tipoDestino === "carpeta"
              ? "Ruta local de la carpeta compartida"
              : "URL del repositorio Git remoto (privado)"}
          </label>
          <input
            id="sync-destino"
            type="text"
            className={`form-control ${errorSync?.campo === "destino" ? "input-error" : ""}`}
            value={destino}
            onChange={(e) => onCambiarDestino(e.target.value)}
            placeholder={
              tipoDestino === "carpeta"
                ? "/home/usuario/Sync/cuentas-claras"
                : "https://github.com/usuario/mi-libro-privado.git"
            }
          />
          {tipoDestino === "carpeta" && (
            <p className="field-hint">
              Usa una carpeta sincronizada en este dispositivo. Un enlace web de
              Google Drive no funciona como ruta.
            </p>
          )}
        </div>

        {tipoDestino === "git" && (
          <div className="form-row">
            <div>
              <label className="form-label" htmlFor="sync-rama">
                Rama
              </label>
              <input
                id="sync-rama"
                type="text"
                className="form-control"
                value={ramaGit}
                onChange={(e) => onCambiarRamaGit(e.target.value)}
                placeholder="main"
              />
            </div>
            <div>
              <label className="form-label" htmlFor="sync-git-user">
                Usuario Git (opcional)
              </label>
              <input
                id="sync-git-user"
                type="text"
                className="form-control"
                value={usuarioGit}
                onChange={(e) => onCambiarUsuarioGit(e.target.value)}
                placeholder="tu-usuario"
              />
            </div>
          </div>
        )}

        {tipoDestino === "git" && (
          <div className="form-group">
            <label className="form-label" htmlFor="sync-git-token">
              Token / Contraseña Git
            </label>
            <CampoSecreto
              id="sync-git-token"
              nombre="token de Git"
              autoComplete="new-password"
              className={`form-control ${errorSync?.campo === "credenciales" ? "input-error" : ""}`}
              value={credencialGit}
              onChange={(e) => onCambiarCredencialGit(e.target.value)}
              placeholder={
                estadoSync?.tieneCredencialGit
                  ? "Guardada en el sistema (dejar vacío para conservar)"
                  : "Token de acceso personal"
              }
            />
          </div>
        )}

        <div className="form-group">
          <label className="form-label" htmlFor="sync-frase">
            Frase de paso de cifrado (mínimo 12 caracteres)
          </label>
          <CampoSecreto
            key={tipoDestino}
            id="sync-frase"
            nombre="frase de sincronización"
            autoComplete="new-password"
            className={`form-control ${errorSync?.campo === "frase" ? "input-error" : ""}`}
            value={fraseSync}
            onChange={(e) => onCambiarFraseSync(e.target.value)}
            placeholder={
              estadoSync?.tipo === tipoDestino && estadoSync?.tieneFrase
                ? "Guardada en el almacén del SO (dejar vacío para conservar)"
                : "Usa la misma frase en todos tus dispositivos"
            }
          />
          <span className="field-hint">
            Se guarda en el almacén de secretos del sistema operativo, nunca en
            el libro ni en el destino.
          </span>
        </div>

        <div className="form-actions">
          {estadoSync?.configurado && (
            <button
              type="button"
              className="btn btn-danger btn-sm"
              onClick={onQuitarDestino}
            >
              Quitar destino
            </button>
          )}
          <button
            type="submit"
            className="btn btn-primary"
            disabled={guardandoConfig}
          >
            {guardandoConfig ? "Guardando…" : "Guardar configuración"}
          </button>
        </div>
      </form>
    </section>
  );
}
