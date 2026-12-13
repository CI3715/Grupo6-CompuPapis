"use client";

import { invoke } from "@tauri-apps/api/core";
import { useEffect, useRef, useState } from "react";
import LogoCuentasClaras from "@/app/LogoCuentasClaras";
import type { EstadoSincronizacion } from "@/app/sincronizacion";
import {
  siguientePestanaPorTeclado,
  type PestanaAuth,
} from "@/lib/accesibilidad";
import { formatearFechaHora } from "@/lib/utilidades";

export interface UsuarioSesion {
  id: string;
  nombre_usuario: string;
  nombre_visible: string;
  correo: string;
  fecha_alta?: string;
  expira_en?: string;
  vencimiento?: string;
  id_sesion?: string;
}

interface ErrorDominio {
  campo: string;
  mensaje: string;
}

interface AuthBarProps {
  usuario: UsuarioSesion | null;
  sesionVencida: boolean;
  vistaAuth: "ninguna" | "login" | "registro" | "perfil";
  onCambiarVistaAuth: (
    vista: "ninguna" | "login" | "registro" | "perfil",
  ) => void;
  onCerrarSesion: () => void;
  sincronizacion?: EstadoSincronizacion;
}

const ORDEN_PESTANAS_AUTH: readonly PestanaAuth[] = ["login", "registro"];

// --- BARRA SUPERIOR DE SESIÓN ---
export function TopAuthBar({
  usuario,
  sesionVencida,
  vistaAuth,
  onCambiarVistaAuth,
  onCerrarSesion,
  sincronizacion,
}: AuthBarProps) {
  return (
    <>
      <nav className="top-auth-bar" aria-label="Barra superior de sesión">
        <div className="top-auth-brand">
          <span className="brand-mark">
            <LogoCuentasClaras size="xs" decorativo />
            <span>Cuentas Claras</span>
          </span>
          <span className="top-auth-status top-auth-tagline">
            Modo Local-First • Datos financieros 100% en este dispositivo
          </span>
        </div>

        <div className="top-auth-actions">
          {usuario ? (
            <>
              {sincronizacion && (
                <>
                  <span className="top-auth-status" role="status">
                    {sincronizacion.sincronizando
                      ? "Sincronizando…"
                      : sincronizacion.ultimaSync
                        ? `Última sincronización: ${formatearFechaHora(sincronizacion.ultimaSync)}`
                        : "Aún sin sincronizar"}
                    {sincronizacion.errorSync &&
                      ` · ${sincronizacion.errorSync}`}
                  </span>
                  <button
                    type="button"
                    className="btn btn-ghost btn-sm"
                    disabled={sincronizacion.sincronizando}
                    onClick={() => void sincronizacion.sincronizar()}
                  >
                    Sincronizar
                  </button>
                  <button
                    type="button"
                    className="btn btn-ghost btn-sm"
                    title="Reiniciar cursor a cero"
                    disabled={sincronizacion.sincronizando}
                    onClick={() => void sincronizacion.reiniciarCursor()}
                  >
                    Reiniciar cursor
                  </button>
                </>
              )}
              <button
                type="button"
                className="user-pill"
                onClick={() =>
                  onCambiarVistaAuth(
                    vistaAuth === "perfil" ? "ninguna" : "perfil",
                  )
                }
                title="Ver perfil de usuario"
                aria-expanded={vistaAuth === "perfil"}
              >
                <span className="user-pill-dot" aria-hidden="true" />
                <span>{usuario.nombre_visible}</span>
              </button>
              <button
                type="button"
                className="btn btn-ghost btn-sm"
                onClick={onCerrarSesion}
              >
                Cerrar sesión
              </button>
            </>
          ) : (
            <button
              type="button"
              className="btn btn-primary btn-sm"
              onClick={() =>
                onCambiarVistaAuth(
                  vistaAuth === "ninguna" ? "login" : "ninguna",
                )
              }
            >
              {vistaAuth === "ninguna" ? "Iniciar sesión" : "Cuentas"}
            </button>
          )}
        </div>
      </nav>

      {/* Aviso de sesión expirada (Sección 2.4: no bloquea funciones personales) */}
      {sesionVencida && !usuario && (
        <div className="session-banner-expired" role="status">
          <span>
            <strong>Tu sesión venció, inicia sesión de nuevo.</strong> Tus
            cuentas, movimientos y patrimonio siguen funcionando normalmente.
          </span>
          <button
            type="button"
            className="btn btn-secondary btn-xs"
            onClick={() => onCambiarVistaAuth("login")}
          >
            Iniciar sesión
          </button>
        </div>
      )}
    </>
  );
}

// --- PANTALLAS DE REGISTRO, INICIO DE SESIÓN Y PERFIL ---
interface AuthScreensProps {
  vista: "login" | "registro" | "perfil";
  usuario: UsuarioSesion | null;
  onCambiarVista: (vista: "ninguna" | "login" | "registro" | "perfil") => void;
  onAutenticado: (usuario: UsuarioSesion) => void;
  onCerrarSesion: () => void;
  onSesionVencida: () => void;
}

export function AuthScreens({
  vista,
  usuario,
  onCambiarVista,
  onAutenticado,
  onCerrarSesion,
  onSesionVencida,
}: AuthScreensProps) {
  // Estados Login
  const [correoLogin, setCorreoLogin] = useState("");
  const [passwordLogin, setPasswordLogin] = useState("");
  const [mostrarPasswordLogin, setMostrarPasswordLogin] = useState(false);
  const [usarLibroAnterior, setUsarLibroAnterior] = useState(false);

  // Estados Registro
  const [nombreUsuario, setNombreUsuario] = useState("");
  const [nombreVisible, setNombreVisible] = useState("");
  const [correoRegistro, setCorreoRegistro] = useState("");
  const [passwordRegistro, setPasswordRegistro] = useState("");
  const [mostrarPasswordRegistro, setMostrarPasswordRegistro] = useState(false);

  // Estados Feedback y Perfil Detallado
  const [cargando, setCargando] = useState(false);
  const [error, setError] = useState<ErrorDominio | null>(null);
  const [mensajeExito, setMensajeExito] = useState<string | null>(null);
  const [perfilConsultado, setPerfilConsultado] =
    useState<UsuarioSesion | null>(null);

  const tabLoginRef = useRef<HTMLButtonElement | null>(null);
  const tabRegistroRef = useRef<HTMLButtonElement | null>(null);

  const perfilDetallado =
    usuario && perfilConsultado?.id === usuario.id
      ? { ...usuario, ...perfilConsultado }
      : usuario;

  // La consulta se descarta si se abandona el perfil antes de recibir respuesta.
  useEffect(() => {
    if (vista !== "perfil") return;
    let activo = true;
    invoke<UsuarioSesion>("obtener_perfil")
      .then((datos) => {
        if (activo) setPerfilConsultado(datos);
      })
      .catch((err: unknown) => {
        if (
          activo &&
          typeof err === "object" &&
          err !== null &&
          "campo" in err &&
          err.campo === "sesion"
        )
          onSesionVencida();
      });
    return () => {
      activo = false;
    };
  }, [vista, onSesionVencida]);

  const cambiarVista = (
    siguiente: "ninguna" | "login" | "registro" | "perfil",
  ) => {
    setError(null);
    setMensajeExito(null);
    setMostrarPasswordLogin(false);
    setMostrarPasswordRegistro(false);
    onCambiarVista(siguiente);
  };

  const manejarTeclaTab = (
    e: React.KeyboardEvent<HTMLButtonElement>,
    actual: PestanaAuth,
  ) => {
    const siguiente = siguientePestanaPorTeclado(
      actual,
      e.key,
      ORDEN_PESTANAS_AUTH,
    );
    if (!siguiente || siguiente === actual) return;
    e.preventDefault();
    cambiarVista(siguiente);
    if (siguiente === "login") {
      tabLoginRef.current?.focus();
    } else {
      tabRegistroRef.current?.focus();
    }
  };

  // Formatea errores sin exponer trazas técnicas (RNF-17 y RNF-18)
  const normalizarError = (err: unknown): ErrorDominio => {
    if (
      typeof err === "object" &&
      err !== null &&
      "campo" in err &&
      "mensaje" in err
    ) {
      return err as ErrorDominio;
    }
    const texto = String(err ?? "").toLowerCase();
    if (
      texto.includes("connect") ||
      texto.includes("network") ||
      texto.includes("refused") ||
      texto.includes("timeout") ||
      texto.includes("dns")
    ) {
      return {
        campo: "conexion",
        mensaje:
          "No hay conexión con el servidor en este momento. Puedes seguir usando tus cuentas y movimientos locales sin problemas.",
      };
    }
    return {
      campo: "general",
      mensaje:
        typeof err === "string" && err.trim()
          ? err
          : "No se pudo completar la operación.",
    };
  };

  // Flujo 1: Registro -> invoke('registrar_usuario')
  const manejarRegistro = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    setMensajeExito(null);
    setCargando(true);

    try {
      await invoke("registrar_usuario", {
        nombreUsuario,
        nombreVisible,
        correo: correoRegistro,
        password: passwordRegistro,
      });

      // Limpiamos contraseña de memoria inmediatamente (RNF-05)
      setPasswordRegistro("");
      setMostrarPasswordRegistro(false);
      setMensajeExito(
        "Cuenta creada correctamente. Ahora puedes iniciar sesión con tu correo.",
      );
      setCorreoLogin(correoRegistro);
      onCambiarVista("login");
    } catch (err) {
      setError(normalizarError(err));
    } finally {
      setCargando(false);
    }
  };

  // Flujo 2 y 3: Inicio de sesión -> invoke('iniciar_sesion') y perfil
  const manejarLogin = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    setMensajeExito(null);
    setCargando(true);

    try {
      const respuesta = await invoke<{
        usuario: UsuarioSesion;
        vencimiento: string;
        id_sesion: string;
      }>("iniciar_sesion", {
        correo: correoLogin,
        password: passwordLogin,
        usarLibroAnterior,
      });

      const sesionNormalizada: UsuarioSesion = {
        ...respuesta.usuario,
        vencimiento: respuesta.vencimiento,
        id_sesion: respuesta.id_sesion,
      };

      // Limpiamos contraseña de memoria inmediatamente (RNF-05)
      setPasswordLogin("");
      setMostrarPasswordLogin(false);
      onAutenticado(sesionNormalizada);
      cambiarVista("ninguna");
    } catch (err) {
      setPasswordLogin("");
      setError(normalizarError(err));
    } finally {
      setCargando(false);
    }
  };

  // Vista de Perfil Propio (GET /usuarios/yo)
  if (vista === "perfil" && perfilDetallado) {
    const vigencia = perfilDetallado.vencimiento ?? perfilDetallado.expira_en;
    const iniciales = perfilDetallado.nombre_visible
      .trim()
      .split(/\s+/)
      .slice(0, 2)
      .map((p) => p[0]?.toUpperCase() ?? "")
      .join("");

    return (
      <section
        className="auth-profile-container"
        aria-label="Perfil de usuario"
      >
        <div className="form-card auth-profile-card">
          <div className="auth-card-header">
            <div className="auth-profile-heading">
              <span className="auth-profile-avatar" aria-hidden="true">
                {iniciales || "U"}
              </span>
              <div>
                <h1 className="form-title">Perfil de usuario</h1>
                <p className="form-subtitle">
                  Identidad verificada en el servidor. Ningún dato financiero
                  sale de tu dispositivo.
                </p>
              </div>
            </div>
            <button
              type="button"
              className="btn btn-ghost btn-icon"
              aria-label="Cerrar perfil"
              onClick={() => cambiarVista("ninguna")}
            >
              ✕
            </button>
          </div>

          <div className="profile-card-grid">
            <div className="profile-item-box">
              <span className="profile-item-label">Nombre visible</span>
              <span className="profile-item-value">
                {perfilDetallado.nombre_visible}
              </span>
            </div>
            <div className="profile-item-box">
              <span className="profile-item-label">Nombre de usuario</span>
              <span className="profile-item-value">
                @{perfilDetallado.nombre_usuario}
              </span>
            </div>
            <div className="profile-item-box">
              <span className="profile-item-label">Correo electrónico</span>
              <span className="profile-item-value">
                {perfilDetallado.correo}
              </span>
            </div>
            {vigencia && (
              <div className="profile-item-box">
                <span className="profile-item-label">Vigencia de sesión</span>
                <span className="profile-item-value">
                  {formatearFechaHora(vigencia)}
                </span>
              </div>
            )}
          </div>

          <div className="form-actions form-actions-spaced">
            <button
              type="button"
              className="btn btn-secondary"
              onClick={() => cambiarVista("ninguna")}
            >
              Volver a mis cuentas
            </button>
            <button
              type="button"
              className="btn btn-danger"
              onClick={onCerrarSesion}
            >
              Cerrar sesión
            </button>
          </div>
        </div>
      </section>
    );
  }

  // Vistas de Inicio de Sesión y Registro (layout de 2 columnas en desktop, 1 columna en móvil)
  const esLogin = vista === "login";

  return (
    <section
      className="auth-layout-wrapper"
      aria-label="Autenticación de cuenta"
    >
      <div className="auth-layout">
        {/* PANEL DE MARCA Y PRIVACIDAD (visible lateralmente en desktop, compacto arriba en móvil) */}
        <aside
          className="auth-brand-panel"
          aria-label="Información de Cuentas Claras"
        >
          <div className="auth-brand-top">
            <LogoCuentasClaras size="lg" decorativo />
            <div>
              <span className="auth-brand-eyebrow">Local-First</span>
              <h1 className="auth-brand-title">Cuentas Claras</h1>
            </div>
          </div>

          <p className="auth-brand-lead">
            {esLogin
              ? "Inicia sesión si deseas sincronizar gastos compartidos con amigos y grupos."
              : "Crea una cuenta opcional para compartir gastos en grupo con tus contactos."}
          </p>

          <ul className="auth-benefits-list">
            <li>
              <span className="auth-benefit-check" aria-hidden="true">
                ✓
              </span>
              <span>
                <strong>100% privado en tu dispositivo:</strong> cuentas,
                movimientos, categorías, presupuestos e informes nunca salen al
                servidor.
              </span>
            </li>
            <li>
              <span className="auth-benefit-check" aria-hidden="true">
                ✓
              </span>
              <span>
                <strong>Funciona sin conexión:</strong> puedes continuar sin
                cuenta en cualquier momento.
              </span>
            </li>
            <li>
              <span className="auth-benefit-check" aria-hidden="true">
                ✓
              </span>
              <span>
                <strong>Solo para funciones sociales:</strong> el servidor
                únicamente coordina invitaciones y partes de grupos.
              </span>
            </li>
          </ul>
        </aside>

        {/* PANEL DE FORMULARIO */}
        <div className="form-card auth-form-panel">
          <div className="auth-card-header">
            <div>
              <span className="header-tag">
                Cuenta en el servidor (Opcional)
              </span>
              <h2 className="auth-form-heading">
                {esLogin ? "Bienvenido de vuelta" : "Crea tu cuenta"}
              </h2>
            </div>
            <button
              type="button"
              className="btn btn-ghost btn-icon"
              aria-label="Cerrar pantalla de sesión"
              onClick={() => cambiarVista("ninguna")}
            >
              ✕
            </button>
          </div>

          {/* Selector entre Iniciar sesión y Registrarse */}
          <div className="auth-tabs" role="tablist" aria-label="Tipo de acceso">
            <button
              ref={tabLoginRef}
              id="tab-login"
              type="button"
              role="tab"
              aria-selected={esLogin}
              aria-controls="panel-login"
              tabIndex={esLogin ? 0 : -1}
              className={`auth-tab ${esLogin ? "active" : ""}`}
              onClick={() => cambiarVista("login")}
              onKeyDown={(e) => manejarTeclaTab(e, "login")}
            >
              Iniciar sesión
            </button>
            <button
              ref={tabRegistroRef}
              id="tab-registro"
              type="button"
              role="tab"
              aria-selected={!esLogin}
              aria-controls="panel-registro"
              tabIndex={!esLogin ? 0 : -1}
              className={`auth-tab ${!esLogin ? "active" : ""}`}
              onClick={() => cambiarVista("registro")}
              onKeyDown={(e) => manejarTeclaTab(e, "registro")}
            >
              Crear cuenta
            </button>
          </div>

          {mensajeExito && (
            <div className="success-alert" role="status">
              {mensajeExito}
            </div>
          )}

          {error && (
            <div id="auth-error-msg" className="error-alert" role="alert">
              <div className="error-alert-body">
                <strong aria-hidden="true">!</strong>
                <div>
                  {error.campo !== "general" && error.campo !== "conexion" && (
                    <strong>Campo «{error.campo}»: </strong>
                  )}
                  <span>{error.mensaje}</span>
                </div>
              </div>
            </div>
          )}

          {esLogin ? (
            <form
              id="panel-login"
              role="tabpanel"
              aria-labelledby="tab-login"
              onSubmit={manejarLogin}
              noValidate
            >
              <div className="form-group">
                <label className="form-label" htmlFor="login-correo">
                  Correo electrónico
                </label>
                <input
                  id="login-correo"
                  type="email"
                  value={correoLogin}
                  onChange={(e) => setCorreoLogin(e.target.value)}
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
                <div className="password-input-row">
                  <input
                    id="login-password"
                    type={mostrarPasswordLogin ? "text" : "password"}
                    value={passwordLogin}
                    onChange={(e) => setPasswordLogin(e.target.value)}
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
                    className="btn btn-secondary btn-sm password-toggle-btn"
                    aria-pressed={mostrarPasswordLogin}
                    aria-label={
                      mostrarPasswordLogin
                        ? "Ocultar contraseña de inicio de sesión"
                        : "Mostrar contraseña de inicio de sesión"
                    }
                    onClick={() => setMostrarPasswordLogin((prev) => !prev)}
                  >
                    {mostrarPasswordLogin ? "Ocultar" : "Mostrar"}
                  </button>
                </div>
              </div>
              <label>
                <input
                  type="checkbox"
                  checked={usarLibroAnterior}
                  onChange={(e) => setUsarLibroAnterior(e.target.checked)}
                />{" "}
                Usar el libro anterior (solo si todos sus datos son tuyos)
              </label>
              <div className="form-actions auth-form-actions">
                <button
                  type="button"
                  className="btn btn-ghost"
                  onClick={() => cambiarVista("ninguna")}
                >
                  Continuar sin cuenta
                </button>
                <button
                  type="submit"
                  className="btn btn-primary"
                  disabled={cargando}
                >
                  {cargando ? "Ingresando…" : "Iniciar sesión"}
                </button>
              </div>
            </form>
          ) : (
            <form
              id="panel-registro"
              role="tabpanel"
              aria-labelledby="tab-registro"
              onSubmit={manejarRegistro}
              noValidate
            >
              <div className="form-row auth-register-grid">
                <div className="form-group">
                  <label className="form-label" htmlFor="registro-usuario">
                    Nombre de usuario
                  </label>
                  <input
                    id="registro-usuario"
                    type="text"
                    value={nombreUsuario}
                    onChange={(e) => setNombreUsuario(e.target.value)}
                    placeholder="ej: elias_01"
                    autoComplete="username"
                    aria-invalid={
                      error?.campo === "nombre_usuario" || undefined
                    }
                    aria-describedby="hint-registro-usuario"
                    className={`form-control ${error?.campo === "nombre_usuario" ? "input-error" : ""}`}
                  />
                  <span id="hint-registro-usuario" className="field-hint">
                    De 3 a 30 caracteres: minúsculas, dígitos, punto (.) y guion
                    bajo (_).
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
                    onChange={(e) => setNombreVisible(e.target.value)}
                    placeholder="El nombre que verán tus amigos"
                    autoComplete="name"
                    aria-invalid={
                      error?.campo === "nombre_visible" || undefined
                    }
                    aria-describedby={
                      error?.campo === "nombre_visible"
                        ? "auth-error-msg"
                        : undefined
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
                  value={correoRegistro}
                  onChange={(e) => setCorreoRegistro(e.target.value)}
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
                <div className="password-input-row">
                  <input
                    id="registro-password"
                    type={mostrarPasswordRegistro ? "text" : "password"}
                    value={passwordRegistro}
                    onChange={(e) => setPasswordRegistro(e.target.value)}
                    placeholder="Mínimo 10 caracteres"
                    autoComplete="new-password"
                    aria-invalid={error?.campo === "password" || undefined}
                    aria-describedby="hint-registro-password"
                    className={`form-control ${error?.campo === "password" ? "input-error" : ""}`}
                  />
                  <button
                    type="button"
                    className="btn btn-secondary btn-sm password-toggle-btn"
                    aria-pressed={mostrarPasswordRegistro}
                    aria-label={
                      mostrarPasswordRegistro
                        ? "Ocultar contraseña de registro"
                        : "Mostrar contraseña de registro"
                    }
                    onClick={() => setMostrarPasswordRegistro((prev) => !prev)}
                  >
                    {mostrarPasswordRegistro ? "Ocultar" : "Mostrar"}
                  </button>
                </div>
                <span id="hint-registro-password" className="field-hint">
                  Debe tener al menos 10 caracteres.
                </span>
              </div>

              <div className="form-actions auth-form-actions">
                <button
                  type="button"
                  className="btn btn-ghost"
                  onClick={() => cambiarVista("login")}
                >
                  Ya tengo cuenta
                </button>
                <button
                  type="submit"
                  className="btn btn-primary"
                  disabled={cargando}
                >
                  {cargando ? "Creando cuenta…" : "Registrarse"}
                </button>
              </div>
            </form>
          )}
        </div>
      </div>
    </section>
  );
}
