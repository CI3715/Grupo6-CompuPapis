"use client";

import styles from "./Auth.module.css";
import type { ErrorAuth } from "./tipos";

interface FormularioRegistroProps {
  nombreUsuario: string;
  nombreVisible: string;
  correo: string;
  password: string;
  mostrarPassword: boolean;
  cargando: boolean;
  error: ErrorAuth | null;
  onCambiarNombreUsuario: (valor: string) => void;
  onCambiarNombreVisible: (valor: string) => void;
  onCambiarCorreo: (valor: string) => void;
  onCambiarPassword: (valor: string) => void;
  onToggleMostrarPassword: () => void;
  onIrLogin: () => void;
  onSubmit: (e: React.FormEvent) => void;
}

export default function FormularioRegistro({
  nombreUsuario,
  nombreVisible,
  correo,
  password,
  mostrarPassword,
  cargando,
  error,
  onCambiarNombreUsuario,
  onCambiarNombreVisible,
  onCambiarCorreo,
  onCambiarPassword,
  onToggleMostrarPassword,
  onIrLogin,
  onSubmit,
}: FormularioRegistroProps) {
  return (
    <form
      id="panel-registro"
      role="tabpanel"
      aria-labelledby="tab-registro"
      onSubmit={onSubmit}
      noValidate
    >
      <div className={`form-row ${styles.registerGrid}`}>
        <div className="form-group">
          <label className="form-label" htmlFor="registro-usuario">
            Nombre de usuario
          </label>
          <input
            id="registro-usuario"
            type="text"
            value={nombreUsuario}
            onChange={(e) => onCambiarNombreUsuario(e.target.value)}
            placeholder="ej: elias_01"
            autoComplete="username"
            aria-invalid={error?.campo === "nombre_usuario" || undefined}
            aria-describedby="hint-registro-usuario"
            className={`form-control ${error?.campo === "nombre_usuario" ? "input-error" : ""}`}
          />
          <span id="hint-registro-usuario" className="field-hint">
            De 3 a 30 caracteres: minúsculas, dígitos, punto (.) y guion bajo
            (_).
          </span>
        </div>

        <div className="form-group">
          <label className="form-label" htmlFor="registro-nombre">
            Nombre visible
          </label>
          <input
            id="registro-nombre"
            type="text"
            value={nombreVisible}
            onChange={(e) => onCambiarNombreVisible(e.target.value)}
            placeholder="El nombre que verán tus amigos"
            autoComplete="name"
            aria-invalid={error?.campo === "nombre_visible" || undefined}
            aria-describedby={
              error?.campo === "nombre_visible" ? "auth-error-msg" : undefined
            }
            className={`form-control ${error?.campo === "nombre_visible" ? "input-error" : ""}`}
          />
        </div>
      </div>

      <div className="form-group">
        <label className="form-label" htmlFor="registro-correo">
          Correo electrónico
        </label>
        <input
          id="registro-correo"
          type="email"
          value={correo}
          onChange={(e) => onCambiarCorreo(e.target.value)}
          placeholder="ejemplo@correo.com"
          autoComplete="email"
          aria-invalid={error?.campo === "correo" || undefined}
          aria-describedby={
            error?.campo === "correo" ? "auth-error-msg" : undefined
          }
          className={`form-control ${error?.campo === "correo" ? "input-error" : ""}`}
        />
      </div>

      <div className="form-group">
        <label className="form-label" htmlFor="registro-password">
          Contraseña
        </label>
        <div className={styles.passwordRow}>
          <input
            id="registro-password"
            type={mostrarPassword ? "text" : "password"}
            value={password}
            onChange={(e) => onCambiarPassword(e.target.value)}
            placeholder="Mínimo 10 caracteres"
            autoComplete="new-password"
            aria-invalid={error?.campo === "password" || undefined}
            aria-describedby="hint-registro-password"
            className={`form-control ${error?.campo === "password" ? "input-error" : ""}`}
          />
          <button
            type="button"
            className={`btn btn-secondary btn-sm ${styles.passwordToggleBtn}`}
            aria-pressed={mostrarPassword}
            aria-label={
              mostrarPassword
                ? "Ocultar contraseña de registro"
                : "Mostrar contraseña de registro"
            }
            onClick={onToggleMostrarPassword}
          >
            {mostrarPassword ? "Ocultar" : "Mostrar"}
          </button>
        </div>
        <span id="hint-registro-password" className="field-hint">
          Debe tener al menos 10 caracteres.
        </span>
      </div>

      <div className="form-actions mt-[22px]">
        <button type="button" className="btn btn-ghost" onClick={onIrLogin}>
          Ya tengo cuenta
        </button>
        <button type="submit" className="btn btn-primary" disabled={cargando}>
          {cargando ? "Creando cuenta…" : "Registrarse"}
        </button>
      </div>
    </form>
  );
}
