"use client";

import { getName, getVersion } from "@tauri-apps/api/app";
import { useEffect, useState } from "react";

export default function PantallaVersion() {
  const [nombre, setNombre] = useState("Cuentas Claras");
  const [version, setVersion] = useState<string | null>(null);
  const [error, setError] = useState(false);

  useEffect(() => {
    let activo = true;
    Promise.all([getName(), getVersion()])
      .then(([n, v]) => {
        if (!activo) return;
        setNombre(n);
        setVersion(v);
      })
      .catch(() => {
        if (activo) setError(true);
      });
    return () => {
      activo = false;
    };
  }, []);

  return (
    <main className="page-view">
      <section className="hero-card" aria-label="Version de la aplicación">
        <div className="hero-top">
          <div>
            <span className="hero-eyebrow">Cuentas Claras • Local-First</span>
            <h1 className="hero-title">{nombre}</h1>
            <div className="hero-meta-row">
              <span className="hero-badge">
                {version ? `Versión ${version}` : "Versión —"}
              </span>
            </div>
          </div>
        </div>
      </section>

      {error && (
        <div className="error-alert" role="alert">
          No se pudo leer la versión. Abre la aplicación con Tauri.
        </div>
      )}

      <section className="form-card">
        <h2 className="section-title">Información</h2>
        <div className="profile-card-grid">
          <div>
            <span className="profile-item-label">Versión</span>
            <span className="profile-item-value">{version ?? "—"}</span>
          </div>
          <div>
            <span className="profile-item-label">Licencia</span>
            <span className="profile-item-value">MIT</span>
          </div>
          <div>
            <span className="profile-item-label">Datos</span>
            <span className="profile-item-value">
              Guardados solo en este dispositivo
            </span>
          </div>
        </div>
      </section>
    </main>
  );
}