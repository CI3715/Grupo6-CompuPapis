"use client";

import { formatearFechaHora } from "@/lib/utilidades";

import styles from "./Auth.module.css";
import type { UsuarioSesion } from "./tipos";

interface VistaPerfilProps {
  perfil: UsuarioSesion;
  onCerrarVista: () => void;
  onCerrarSesion: () => void;
}

export default function VistaPerfil({
  perfil,
  onCerrarVista,
  onCerrarSesion,
}: VistaPerfilProps) {
  const vigencia = perfil.vencimiento ?? perfil.expira_en;
  const iniciales = perfil.nombre_visible
    .trim()
    .split(/\s+/)
    .slice(0, 2)
    .map((p) => p[0]?.toUpperCase() ?? "")
    .join("");

  return (
    <section className={styles.profileContainer} aria-label="Perfil de usuario">
      <div className={`form-card ${styles.profileCard}`}>
        <div className="mb-3.5 flex items-start justify-between gap-3">
          <div className="flex items-center gap-3.5">
            <span className={styles.profileAvatar} aria-hidden="true">
              {iniciales || "U"}
            </span>
            <div>
              <h1 className="form-title">Perfil de usuario</h1>
              <p className="form-subtitle">
                Identidad verificada en el servidor. Ningún dato financiero sale
                de tu dispositivo.
              </p>
            </div>
          </div>
          <button
            type="button"
            className="btn btn-ghost btn-icon"
            aria-label="Cerrar perfil"
            onClick={onCerrarVista}
          >
            ✕
          </button>
        </div>

        <div className="profile-card-grid">
          <div className={styles.profileItemBox}>
            <span className="profile-item-label">Nombre visible</span>
            <span className="profile-item-value">{perfil.nombre_visible}</span>
          </div>
          <div className={styles.profileItemBox}>
            <span className="profile-item-label">Nombre de usuario</span>
            <span className="profile-item-value">@{perfil.nombre_usuario}</span>
          </div>
          <div className={styles.profileItemBox}>
            <span className="profile-item-label">Correo electrónico</span>
            <span className="profile-item-value">{perfil.correo}</span>
          </div>
          {vigencia && (
            <div className={styles.profileItemBox}>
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
            onClick={onCerrarVista}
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
