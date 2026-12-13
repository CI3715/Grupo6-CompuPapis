"use client";

import { invoke } from "@tauri-apps/api/core";
import { useEffect, useRef, useState } from "react";

import {
  siguientePestanaPorTeclado,
  type PestanaAuth,
} from "@/lib/accesibilidad";

import styles from "./Auth.module.css";
import FormularioLogin from "./FormularioLogin";
import FormularioRegistro from "./FormularioRegistro";
import PanelMarcaAuth from "./PanelMarcaAuth";
import type { ErrorAuth, UsuarioSesion } from "./tipos";
import VistaPerfil from "./VistaPerfil";

export type { UsuarioSesion } from "./tipos";

interface AuthViewProps {
  vista: "login" | "registro" | "perfil";
  usuario: UsuarioSesion | null;
  onCambiarVista: (vista: "ninguna" | "login" | "registro" | "perfil") => void;
  onAutenticado: (usuario: UsuarioSesion) => void;
  onCerrarSesion: () => void;
  onSesionVencida: () => void;
}

const ORDEN_PESTANAS_AUTH: readonly PestanaAuth[] = ["login", "registro"];

function normalizarErrorAuth(err: unknown): ErrorAuth {
  if (
    typeof err === "object" &&
    err !== null &&
    "campo" in err &&
    "mensaje" in err
  ) {
    return err as ErrorAuth;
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
}

export default function AuthView({
  vista,
  usuario,
  onCambiarVista,
  onAutenticado,
  onCerrarSesion,
  onSesionVencida,
}: AuthViewProps) {
  const [correoLogin, setCorreoLogin] = useState("");
  const [passwordLogin, setPasswordLogin] = useState("");
  const [mostrarPasswordLogin, setMostrarPasswordLogin] = useState(false);
  const [usarLibroAnterior, setUsarLibroAnterior] = useState(false);

  const [nombreUsuario, setNombreUsuario] = useState("");
  const [nombreVisible, setNombreVisible] = useState("");
  const [correoRegistro, setCorreoRegistro] = useState("");
  const [passwordRegistro, setPasswordRegistro] = useState("");
  const [mostrarPasswordRegistro, setMostrarPasswordRegistro] = useState(false);

  const [cargando, setCargando] = useState(false);
  const [error, setError] = useState<ErrorAuth | null>(null);
  const [mensajeExito, setMensajeExito] = useState<string | null>(null);
  const [perfilConsultado, setPerfilConsultado] =
    useState<UsuarioSesion | null>(null);

  const tabLoginRef = useRef<HTMLButtonElement | null>(null);
  const tabRegistroRef = useRef<HTMLButtonElement | null>(null);

  const perfilDetallado =
    usuario && perfilConsultado?.id === usuario.id
      ? { ...usuario, ...perfilConsultado }
      : usuario;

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

      setPasswordRegistro("");
      setMostrarPasswordRegistro(false);
      setMensajeExito(
        "Cuenta creada correctamente. Ahora puedes iniciar sesión con tu correo.",
      );
      setCorreoLogin(correoRegistro);
      onCambiarVista("login");
    } catch (err) {
      setError(normalizarErrorAuth(err));
    } finally {
      setCargando(false);
    }
  };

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

      setPasswordLogin("");
      setMostrarPasswordLogin(false);
      onAutenticado(sesionNormalizada);
      cambiarVista("ninguna");
    } catch (err) {
      setPasswordLogin("");
      setError(normalizarErrorAuth(err));
    } finally {
      setCargando(false);
    }
  };

  if (vista === "perfil" && perfilDetallado) {
    return (
      <VistaPerfil
        perfil={perfilDetallado}
        onCerrarVista={() => cambiarVista("ninguna")}
        onCerrarSesion={onCerrarSesion}
      />
    );
  }

  const esLogin = vista === "login";

  return (
    <section
      className={styles.layoutWrapper}
      aria-label="Autenticación de cuenta"
    >
      <div className={styles.layout}>
        <PanelMarcaAuth esLogin={esLogin} />

        <div className={`form-card ${styles.formPanel}`}>
          <div className="mb-3.5 flex items-start justify-between gap-3">
            <div>
              <span className="header-tag">
                Cuenta en el servidor (Opcional)
              </span>
              <h2 className={styles.formHeading}>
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
                  {error.mensaje.includes("Ya tienes otro libro guardado") && (
                    <p>
                      Para abrir el libro existente de esta cuenta, desmarca
                      «Usar el libro anterior» e inicia sesión de nuevo. Tu
                      libro anterior se conserva.
                    </p>
                  )}
                </div>
              </div>
            </div>
          )}

          {esLogin ? (
            <FormularioLogin
              correo={correoLogin}
              password={passwordLogin}
              mostrarPassword={mostrarPasswordLogin}
              usarLibroAnterior={usarLibroAnterior}
              cargando={cargando}
              error={error}
              onCambiarCorreo={setCorreoLogin}
              onCambiarPassword={setPasswordLogin}
              onToggleMostrarPassword={() =>
                setMostrarPasswordLogin((prev) => !prev)
              }
              onCambiarUsarLibroAnterior={setUsarLibroAnterior}
              onContinuarSinCuenta={() => cambiarVista("ninguna")}
              onSubmit={(e) => void manejarLogin(e)}
            />
          ) : (
            <FormularioRegistro
              nombreUsuario={nombreUsuario}
              nombreVisible={nombreVisible}
              correo={correoRegistro}
              password={passwordRegistro}
              mostrarPassword={mostrarPasswordRegistro}
              cargando={cargando}
              error={error}
              onCambiarNombreUsuario={setNombreUsuario}
              onCambiarNombreVisible={setNombreVisible}
              onCambiarCorreo={setCorreoRegistro}
              onCambiarPassword={setPasswordRegistro}
              onToggleMostrarPassword={() =>
                setMostrarPasswordRegistro((prev) => !prev)
              }
              onIrLogin={() => cambiarVista("login")}
              onSubmit={(e) => void manejarRegistro(e)}
            />
          )}
        </div>
      </div>
    </section>
  );
}
