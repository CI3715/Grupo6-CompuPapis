"use client";

import styles from "./Auth.module.css";
import type { ErrorAuth } from "./tipos";

interface FormularioLoginProps {
  correo: string;
  password: string;
  mostrarPassword: boolean;
  usarLibroAnterior: boolean;
  cargando: boolean;
  error: ErrorAuth | null;
  onCambiarCorreo: (valor: string) => void;
  onCambiarPassword: (valor: string) => void;
  onToggleMostrarPassword: () => void;
  onCambiarUsarLibroAnterior: (valor: boolean) => void;
  onContinuarSinCuenta: () => void;
  onSubmit: (e: React.FormEvent) => void;
}

export default function FormularioLogin({
  correo,
  password,
  mostrarPassword,
  usarLibroAnterior,
  cargando,
  error,
  onCambiarCorreo,
  onCambiarPassword,
  onToggleMostrarPassword,
  onCambiarUsarLibroAnterior,
  onContinuarSinCuenta,
  onSubmit,
}: FormularioLoginProps) {
  return (
    <form
      id="panel-login"
      role="tabpanel"
      aria-labelledby="tab-login"
      onSubmit={onSubmit}
      noValidate
    >
      <div className="form-group">
        <label className="form-label" htmlFor="login-correo">
          Correo electrónico
        </label>
        <input
          id="login-correo"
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
        <label className="form-label" htmlFor="login-password">
          Contraseña
        </label>
        <div className={styles.passwordRow}>
          <input
            id="login-password"
            type={mostrarPassword ? "text" : "password"}
            value={password}
            onChange={(e) => onCambiarPassword(e.target.value)}
            placeholder="Introduce tu contraseña"
            autoComplete="current-password"
            aria-invalid={error?.campo === "password" || undefined}
            aria-describedby={
              error?.campo === "password" ? "auth-error-msg" : undefined
            }
            className={`form-control ${error?.campo === "password" ? "input-error" : ""}`}
          />
          <button
            type="button"
            className={`btn btn-secondary btn-sm ${styles.passwordToggleBtn}`}
            aria-pressed={mostrarPassword}
            aria-label={
              mostrarPassword
                ? "Ocultar contraseña de inicio de sesión"
                : "Mostrar contraseña de inicio de sesión"
            }
            onClick={onToggleMostrarPassword}
          >
            {mostrarPassword ? "Ocultar" : "Mostrar"}
          </button>
        </div>
      </div>

      <label className="checkbox-row mt-2">
        <input
          type="checkbox"
          checked={usarLibroAnterior}
          onChange={(e) => onCambiarUsarLibroAnterior(e.target.checked)}
        />{" "}
        Usar el libro anterior (solo si todos sus datos son tuyos)
      </label>

      <div className="form-actions mt-[22px]">
        <button
          type="button"
          className="btn btn-ghost"
          onClick={onContinuarSinCuenta}
        >
          Continuar sin cuenta
        </button>
        <button type="submit" className="btn btn-primary" disabled={cargando}>
          {cargando ? "Ingresando…" : "Iniciar sesión"}
        </button>
      </div>
    </form>
  );
}
