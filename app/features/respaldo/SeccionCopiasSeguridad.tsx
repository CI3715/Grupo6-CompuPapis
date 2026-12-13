"use client";

import { RechazadoItem } from "@/app/ResolverConflictoGasto";
import CampoSecreto from "@/components/ui/CampoSecreto";

import type {
  ErrorDominio,
  ResultadoFusion,
  ResumenExportacion,
} from "@/lib/tipos";

interface SeccionCopiasSeguridadProps {
  exportarCifrado: boolean;
  rutaExportar: string;
  fraseExportar: string;
  confirmarFraseExportar: string;
  exportando: boolean;
  errorExportar: ErrorDominio | null;
  resumenExportar: ResumenExportacion | null;
  onCambiarModoExportacion: (cifrado: boolean) => void;
  onCambiarRutaExportar: (valor: string) => void;
  onCambiarFraseExportar: (valor: string) => void;
  onCambiarConfirmarFraseExportar: (valor: string) => void;
  onExportar: (e: React.FormEvent) => void;
  rutaImportar: string;
  fraseImportar: string;
  archivoEsCifrado: boolean | null;
  importando: boolean;
  errorImportar: ErrorDominio | null;
  resultadoImportar: ResultadoFusion | null;
  onCambiarRutaImportar: (valor: string) => void;
  onCambiarFraseImportar: (valor: string) => void;
  onComprobarArchivo: () => void;
  onImportar: (e: React.FormEvent) => void;
  alCambiarLibro: () => Promise<void>;
}

export default function SeccionCopiasSeguridad({
  exportarCifrado,
  rutaExportar,
  fraseExportar,
  confirmarFraseExportar,
  exportando,
  errorExportar,
  resumenExportar,
  onCambiarModoExportacion,
  onCambiarRutaExportar,
  onCambiarFraseExportar,
  onCambiarConfirmarFraseExportar,
  onExportar,
  rutaImportar,
  fraseImportar,
  archivoEsCifrado,
  importando,
  errorImportar,
  resultadoImportar,
  onCambiarRutaImportar,
  onCambiarFraseImportar,
  onComprobarArchivo,
  onImportar,
  alCambiarLibro,
}: SeccionCopiasSeguridadProps) {
  return (
    <div className="social-grid">
      <section className="form-card" aria-label="Exportar copia de seguridad">
        <h2 className="form-title">Exportar copia de seguridad</h2>
        <p className="form-subtitle">
          Genera un único archivo con todos los eventos de tu libro. No modifica
          tu libro ni incluye credenciales ni tokens.
        </p>

        <div className="auth-tabs" role="radiogroup" aria-label="Formato">
          <button
            type="button"
            className={`auth-tab ${exportarCifrado ? "active" : ""}`}
            onClick={() => onCambiarModoExportacion(true)}
          >
            Cifrado (recomendado)
          </button>
          <button
            type="button"
            className={`auth-tab ${!exportarCifrado ? "active" : ""}`}
            onClick={() => onCambiarModoExportacion(false)}
          >
            Sin cifrar (texto legible)
          </button>
        </div>

        {exportarCifrado ? (
          <div className="warning-alert" role="note">
            <strong>Importante:</strong> cifra tu copia con Argon2id y
            AES-256-GCM.{" "}
            <strong>
              Si olvidas la frase de paso, el respaldo no se puede recuperar.
            </strong>
          </div>
        ) : (
          <div className="warning-alert" role="note">
            <strong>Advertencia de privacidad:</strong> el archivo sin cifrar
            contiene tus cuentas y movimientos en texto plano legible para
            revisarlo o reconstruir saldos con otra herramienta. Guárdalo en un
            lugar seguro.
          </div>
        )}

        {errorExportar && (
          <div className="error-alert" role="alert">
            <div className="error-alert-body">
              <strong aria-hidden="true">!</strong>
              <span>{errorExportar.mensaje}</span>
            </div>
          </div>
        )}

        {resumenExportar && (
          <div className="success-alert" role="status">
            <strong>Copia exportada correctamente.</strong>{" "}
            {resumenExportar.cantidadEventos} eventos guardados en{" "}
            <code>{resumenExportar.ruta}</code> (
            {resumenExportar.cifrado ? "cifrado" : "sin cifrar"}).
          </div>
        )}

        <form onSubmit={onExportar} noValidate>
          <div className="form-group">
            <label className="form-label" htmlFor="ruta-exportar">
              Ruta del archivo de destino
            </label>
            <input
              id="ruta-exportar"
              type="text"
              className={`form-control ${errorExportar?.campo === "ruta" ? "input-error" : ""}`}
              value={rutaExportar}
              onChange={(e) => onCambiarRutaExportar(e.target.value)}
              placeholder="/ruta/cuentas-claras.ccbackup"
            />
          </div>

          {exportarCifrado && (
            <>
              <div className="form-group">
                <label className="form-label" htmlFor="frase-exportar">
                  Frase de paso (mínimo 12 caracteres)
                </label>
                <CampoSecreto
                  id="frase-exportar"
                  nombre="frase de exportación"
                  autoComplete="new-password"
                  className={`form-control ${errorExportar?.campo === "frase" ? "input-error" : ""}`}
                  value={fraseExportar}
                  onChange={(e) => onCambiarFraseExportar(e.target.value)}
                  placeholder="Escribe una frase larga y memorable"
                />
              </div>

              <div className="form-group">
                <label
                  className="form-label"
                  htmlFor="confirmar-frase-exportar"
                >
                  Repite la frase de paso
                </label>
                <CampoSecreto
                  id="confirmar-frase-exportar"
                  nombre="confirmación de la frase"
                  autoComplete="new-password"
                  className={`form-control ${errorExportar?.campo === "confirmacion" ? "input-error" : ""}`}
                  value={confirmarFraseExportar}
                  onChange={(e) =>
                    onCambiarConfirmarFraseExportar(e.target.value)
                  }
                  placeholder="Confirma tu frase de paso"
                />
              </div>
            </>
          )}

          <div className="form-actions">
            <button
              type="submit"
              className="btn btn-primary"
              disabled={exportando}
            >
              {exportando ? "Exportando…" : "Exportar copia de seguridad"}
            </button>
          </div>
        </form>
      </section>

      <section className="form-card" aria-label="Importar copia de seguridad">
        <h2 className="form-title">Importar copia de seguridad</h2>
        <p className="form-subtitle">
          Fusiona eventos en una sola transacción: nunca borra eventos locales y
          puedes importar el mismo archivo varias veces sin duplicar nada.
        </p>

        {errorImportar && (
          <div className="error-alert" role="alert">
            <div className="error-alert-body">
              <strong aria-hidden="true">!</strong>
              <span>{errorImportar.mensaje}</span>
            </div>
          </div>
        )}

        {resultadoImportar && (
          <div className="success-alert" role="status">
            <strong>Importación completada:</strong> {resultadoImportar.nuevos}{" "}
            nuevos, {resultadoImportar.yaExistian} ya existían
            {resultadoImportar.rechazados.length > 0
              ? `, ${resultadoImportar.rechazados.length} rechazados`
              : ", 0 rechazados"}
            .
            {resultadoImportar.rechazados.length > 0 && (
              <div className="mt-sm">
                {resultadoImportar.rechazados.map((r) => (
                  <RechazadoItem
                    key={r.eventoId}
                    r={r}
                    etiqueta="Evento"
                    alResolver={alCambiarLibro}
                  />
                ))}
              </div>
            )}
          </div>
        )}

        <form onSubmit={onImportar} noValidate>
          <div className="form-group">
            <label className="form-label" htmlFor="ruta-importar">
              Ruta del archivo a importar
            </label>
            <div className="social-inline">
              <input
                id="ruta-importar"
                type="text"
                className={`form-control ${errorImportar?.campo === "ruta" ? "input-error" : ""}`}
                value={rutaImportar}
                onChange={(e) => onCambiarRutaImportar(e.target.value)}
                placeholder="/ruta/cuentas-claras.ccbackup"
              />
              <button
                type="button"
                className="btn btn-secondary btn-sm"
                onClick={onComprobarArchivo}
              >
                Verificar
              </button>
            </div>
            {archivoEsCifrado !== null && (
              <span className="field-hint">
                {archivoEsCifrado
                  ? "Archivo cifrado detectado: ingresa tu frase de paso."
                  : "Archivo en texto legible (sin cifrar) detectado."}
              </span>
            )}
          </div>

          {archivoEsCifrado !== false && (
            <div className="form-group">
              <label className="form-label" htmlFor="frase-importar">
                Frase de paso (solo si el archivo está cifrado)
              </label>
              <CampoSecreto
                id="frase-importar"
                nombre="frase de importación"
                autoComplete="current-password"
                className={`form-control ${errorImportar?.campo === "frase" ? "input-error" : ""}`}
                value={fraseImportar}
                onChange={(e) => onCambiarFraseImportar(e.target.value)}
                placeholder="Ingresa la frase usada al exportar"
              />
            </div>
          )}

          <div className="form-actions">
            <button
              type="submit"
              className="btn btn-primary"
              disabled={importando}
            >
              {importando ? "Importando…" : "Importar copia"}
            </button>
          </div>
        </form>
      </section>
    </div>
  );
}
