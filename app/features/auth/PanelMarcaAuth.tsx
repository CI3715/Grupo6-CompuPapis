"use client";

import LogoCuentasClaras from "@/app/LogoCuentasClaras";

import styles from "./Auth.module.css";

interface PanelMarcaAuthProps {
  esLogin: boolean;
}

export default function PanelMarcaAuth({ esLogin }: PanelMarcaAuthProps) {
  return (
    <aside
      className={styles.brandPanel}
      aria-label="Información de Cuentas Claras"
    >
      <div className="flex items-center gap-4">
        <LogoCuentasClaras size="lg" decorativo />
        <div>
          <span className="block text-xs font-bold uppercase tracking-[0.08em] text-[#e0e7ff]">
            Local-First
          </span>
          <h1 className={styles.brandTitle}>Cuentas Claras</h1>
        </div>
      </div>

      <p className="m-0 max-w-[46ch] text-base leading-relaxed text-[#eef2ff]">
        {esLogin
          ? "Inicia sesión si deseas sincronizar gastos compartidos con amigos y grupos."
          : "Crea una cuenta opcional para compartir gastos en grupo con tus contactos."}
      </p>

      <ul className={styles.benefitsList}>
        <li>
          <span className={styles.benefitCheck} aria-hidden="true">
            ✓
          </span>
          <span>
            <strong>100% privado en tu dispositivo:</strong> cuentas,
            movimientos, categorías, presupuestos e informes nunca salen al
            servidor.
          </span>
        </li>
        <li>
          <span className={styles.benefitCheck} aria-hidden="true">
            ✓
          </span>
          <span>
            <strong>Funciona sin conexión:</strong> puedes continuar sin cuenta
            en cualquier momento.
          </span>
        </li>
        <li>
          <span className={styles.benefitCheck} aria-hidden="true">
            ✓
          </span>
          <span>
            <strong>Solo para funciones sociales:</strong> el servidor
            únicamente coordina invitaciones y partes de grupos.
          </span>
        </li>
      </ul>
    </aside>
  );
}
