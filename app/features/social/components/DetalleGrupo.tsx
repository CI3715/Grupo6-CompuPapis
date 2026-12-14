"use client";

import { useState } from "react";
import CategoriaGrupoCard from "./CategoriaGrupoCard";
import SimplificarDeudas from "./SimplificarDeudas";
import VistaGasto from "./VistaGasto";
import ListaBalancesGrupo from "@/features/social/components/ListaBalancesGrupo";
import ListaGastosGrupo from "@/features/social/components/ListaGastosGrupo";
import type { Amistades, Detalle } from "@/features/social/types";
import type { Categoria, Cuenta } from "@/lib/tipos";
import { obtenerClaseBadgeMoneda } from "@/lib/utilidades";

interface Props {
  usuarioId: string;
  detalle: Detalle;
  decimalesMoneda: number;
  esAdmin: boolean;
  amistades: Amistades | null;
  cuentas: Cuenta[];
  categorias: Categoria[];
  cuentaGrupo: string;
  categoriaGrupo: string | null;
  ocupado: boolean;
  onVolver: () => void;
  ejecutar: (accion: () => Promise<void>, mensaje?: string) => Promise<void>;
  onInvitarGrupo: (grupoId: string, usuarioId: string) => Promise<void>;
  onElegirCuenta: (grupoId: string, cuentaId: string) => Promise<void>;
  onElegirCategoria: (
    grupoId: string,
    categoria: string | null,
  ) => Promise<void>;
  onRegistrarGasto: (
    grupoId: string,
    datos: Record<string, unknown>,
  ) => Promise<{ pendiente?: boolean }>;
  onExportarResumen: (grupoId: string, ruta: string) => Promise<void>;
}

export default function DetalleGrupo({
  usuarioId,
  detalle,
  decimalesMoneda,
  esAdmin,
  amistades,
  cuentas,
  categorias,
  cuentaGrupo,
  categoriaGrupo,
  ocupado,
  onVolver,
  ejecutar,
  onInvitarGrupo,
  onElegirCuenta,
  onElegirCategoria,
  onRegistrarGasto,
  onExportarResumen,
}: Props) {
  const [seleccion, setSeleccion] = useState("");

  return (
    <div className="social-grid">
      <section className="form-card social-wide">
        <div className="detalle-back">
          <button
            type="button"
            className="btn btn-ghost btn-sm"
            onClick={onVolver}
          >
            ← Grupos
          </button>
        </div>
        <div className="account-name-row">
          <h2 className="form-title">{detalle.nombre}</h2>
          <span className={obtenerClaseBadgeMoneda(detalle.moneda)}>
            {detalle.moneda}
          </span>
        </div>
        <p className="social-muted">
          {detalle.descripcion || "Sin descripción"}
          {detalle.actividad ? ` · ${detalle.actividad}` : ""}
        </p>
        <h3 className="social-subheading">Miembros</h3>
        {detalle.miembros.map((m) => (
          <div className="social-row" key={m.id}>
            <span>
              {m.nombre_visible}{" "}
              <span className="social-muted">@{m.nombre_usuario}</span>
            </span>
            {m.es_admin && (
              <span className="badge badge-grupo">Administrador</span>
            )}
          </div>
        ))}
      </section>

      {esAdmin && (
        <section className="form-card social-wide">
          <h2 className="form-title">Invitar a un amigo</h2>
          <form
            onSubmit={(e) => {
              e.preventDefault();
              void ejecutar(async () => {
                await onInvitarGrupo(detalle.id, seleccion);
                setSeleccion("");
              }, "Invitación enviada.");
            }}
          >
            <label className="form-label" htmlFor="amigo-grupo">
              Amigo
            </label>
            <select
              className="form-control"
              id="amigo-grupo"
              value={seleccion}
              required
              onChange={(e) => setSeleccion(e.target.value)}
            >
              <option value="">Selecciona un amigo</option>
              {amistades?.amigos
                .filter(
                  (a) => !detalle.miembros.some((m) => m.id === a.usuario_id),
                )
                .map((a) => (
                  <option key={a.id} value={a.usuario_id}>
                    {a.nombre_visible} (@{a.nombre_usuario})
                  </option>
                ))}
            </select>
            <div className="form-actions form-actions-spaced">
              <button className="btn btn-primary" disabled={ocupado}>
                Enviar invitación
              </button>
            </div>
          </form>
        </section>
      )}

      <div className="social-wide grid grid-cols-1 md:grid-cols-2 gap-4.5 items-stretch">
        <section className="form-card">
          <h2 className="form-title">Cuenta para mis partes</h2>
          <p className="social-muted">
            Tus partes de los gastos de este grupo se aplicarán en la cuenta que
            elijas. Solo se ofrecen cuentas en {detalle.moneda}. Si la cambias,
            afecta solo a las partes que lleguen después.
          </p>
          <label className="form-label" htmlFor="cuenta-grupo">
            Cuenta
          </label>
          <select
            className="form-control"
            id="cuenta-grupo"
            value={cuentaGrupo}
            disabled={ocupado}
            onChange={(e) => {
              const cuentaId = e.target.value;
              if (!cuentaId) return;
              void ejecutar(
                () => onElegirCuenta(detalle.id, cuentaId),
                "Cuenta del grupo guardada.",
              );
            }}
          >
            <option value="">Selecciona una cuenta</option>
            {cuentas
              .filter((c) => c.moneda === detalle.moneda)
              .map((c) => (
                <option key={c.id} value={c.id}>
                  {c.nombre} ({c.moneda})
                </option>
              ))}
          </select>
          {!cuentas.some((c) => c.moneda === detalle.moneda) && (
            <p className="social-muted">
              No tienes cuentas en {detalle.moneda}. Crea una en Mis cuentas
              para poder recibir tus partes.
            </p>
          )}
        </section>

        <CategoriaGrupoCard
          grupoId={detalle.id}
          categoriaElegida={categoriaGrupo}
          categorias={categorias}
          ocupado={ocupado}
          onCambiarCategoria={(cat) => {
            void ejecutar(
              () => onElegirCategoria(detalle.id, cat),
              cat
                ? `Categoría «${cat}» guardada para las partes futuras de este grupo.`
                : "Categoría restablecida a «Otros gastos» (por defecto).",
            );
          }}
        />
      </div>

      <VistaGasto
        key={detalle.id}
        miembros={detalle.miembros}
        moneda={detalle.moneda}
        decimales={decimalesMoneda}
        registrar={(datos) => onRegistrarGasto(detalle.id, datos)}
      />

      <ListaGastosGrupo detalle={detalle} />

      <ListaBalancesGrupo detalle={detalle} />

      <SimplificarDeudas
        key={JSON.stringify([usuarioId, detalle.id, detalle.balances])}
        grupoId={detalle.id}
        decimales={decimalesMoneda}
        ocupado={ocupado}
        ejecutar={ejecutar}
      />

      <details
        className="form-card social-wide"
        key={`exportar-${detalle.id}`}
      >
        <summary className="form-title m-0! cursor-pointer select-none">
          Exportar resumen de {detalle.nombre}
        </summary>

        <div className="mt-4 space-y-4">
          <p className="social-muted m-0!">
            El resumen incluye los gastos, las partes y los balances del grupo.
          </p>

          <form
            className="space-y-4"
            onSubmit={(e) => {
              e.preventDefault();
              if (ocupado) return;

              const campos = new FormData(e.currentTarget);
              const valor = campos.get("ruta");
              const ruta = typeof valor === "string" ? valor : "";

              void ejecutar(() => onExportarResumen(detalle.id, ruta));
            }}
          >
            <div className="space-y-1.5">
              <label
                className="form-label"
                htmlFor={`ruta-exportar-${detalle.id}`}
              >
                ¿Dónde quieres guardarlo?
              </label>
              <input
                id={`ruta-exportar-${detalle.id}`}
                name="ruta"
                type="text"
                className="form-control"
                placeholder="Vacío para guardar en informes, o ruta completa .csv"
                disabled={ocupado}
              />
              <p className="field-hint m-0!">
                Puedes dejar este campo vacío para guardarlo en informes. Si no,
                escribe la ruta completa del archivo .csv.
              </p>
            </div>

            <div className="space-y-1.5 text-sm text-(--text-muted)">
              <p className="m-0!">El archivo se guarda sin cifrar.</p>
              <p className="m-0!">
                Formato UTF-8, separado por punto y coma (;). Los montos llevan
                punto decimal.
              </p>
              <p className="m-0!">Debes tener conexión para exportar.</p>
            </div>

            <div className="form-actions form-actions-spaced">
              <button
                className="btn btn-primary"
                disabled={ocupado}
                type="submit"
              >
                {ocupado ? "Guardando..." : "Guardar CSV"}
              </button>
            </div>
          </form>
        </div>
      </details>
    </div>
  );
}
