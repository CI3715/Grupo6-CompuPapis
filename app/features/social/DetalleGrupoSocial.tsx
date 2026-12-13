"use client";

import { useState } from "react";

import CategoriaGrupoCard from "@/app/CategoriaGrupoCard";
import SimplificarDeudas from "@/app/SimplificarDeudas";
import VistaGasto from "@/app/VistaGasto";
import type { Categoria, Cuenta } from "@/lib/tipos";
import { obtenerClaseBadgeMoneda } from "@/lib/utilidades";

import { llamarSocial, type Amistades, type Detalle } from "./tipos";

interface DetalleGrupoSocialProps {
  usuarioId: string;
  detalle: Detalle;
  esAdmin: boolean;
  amistades: Amistades | null;
  cuentas: Cuenta[];
  categorias: Categoria[];
  cuentaGrupo: string;
  categoriaGrupo: string | null;
  ocupado: boolean;
  ejecutar: (accion: () => Promise<void>, mensaje?: string) => Promise<void>;
  onVolverGrupos: () => void;
  onElegirCuenta: (grupoId: string, cuentaId: string) => Promise<void>;
  onElegirCategoria: (
    grupoId: string,
    categoria: string | null,
  ) => Promise<void>;
  onActualizarDetalle: (nuevoDetalle: Detalle) => void;
  onSesionVencida: () => void;
  onCargarLocal: () => Promise<void>;
  onSincronizar: () => Promise<void>;
  onError: (mensaje: string) => void;
  onAviso: (mensaje: string) => void;
}

export default function DetalleGrupoSocial({
  usuarioId,
  detalle,
  esAdmin,
  amistades,
  cuentas,
  categorias,
  cuentaGrupo,
  categoriaGrupo,
  ocupado,
  ejecutar,
  onVolverGrupos,
  onElegirCuenta,
  onElegirCategoria,
  onActualizarDetalle,
  onSesionVencida,
  onCargarLocal,
  onSincronizar,
  onError,
  onAviso,
}: DetalleGrupoSocialProps) {
  const [seleccion, setSeleccion] = useState("");

  return (
    <div className="social-grid">
      <section className="form-card social-wide">
        <div className="detalle-back">
          <button
            type="button"
            className="btn btn-ghost btn-sm"
            onClick={onVolverGrupos}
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
        <section className="form-card">
          <h2 className="form-title">Invitar a un amigo</h2>
          <form
            onSubmit={(e) => {
              e.preventDefault();
              void ejecutar(async () => {
                await llamarSocial("invitar_grupo", {
                  id: detalle.id,
                  usuario_id: seleccion,
                });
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
            <button
              className="btn btn-primary social-submit"
              disabled={ocupado}
            >
              Enviar invitación
            </button>
          </form>
        </section>
      )}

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
            No tienes cuentas en {detalle.moneda}. Crea una en Mis cuentas para
            poder recibir tus partes.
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

      <VistaGasto
        key={detalle.id}
        miembros={detalle.miembros}
        moneda={detalle.moneda}
        registrar={async (datos) => {
          let resultado: { pendiente?: boolean };
          try {
            resultado = await llamarSocial<{ pendiente?: boolean }>(
              "registrar_gasto",
              { id: detalle.id, ...datos },
            );
          } catch (e: unknown) {
            if (
              typeof e === "object" &&
              e !== null &&
              "campo" in e &&
              e.campo === "sesion"
            )
              onSesionVencida();
            throw e;
          }
          void onCargarLocal().catch(() => undefined);
          void onSincronizar();
          if (!resultado.pendiente) {
            try {
              const actualizado = await llamarSocial<Detalle>("detalle_grupo", {
                id: detalle.id,
              });
              onActualizarDetalle(actualizado);
            } catch {
              onError(
                "El gasto se guardó, pero no se pudo actualizar el grupo. Vuelve a abrirlo para consultar los datos.",
              );
            }
          }
          return resultado;
        }}
      />

      <section className="form-card social-wide">
        <h2 className="form-title">Gastos</h2>
        {detalle.gastos.length === 0 ? (
          <p className="social-muted">Todavía no hay gastos registrados.</p>
        ) : (
          detalle.gastos.map((g) => (
            <div className="social-row" key={g.id}>
              <div>
                <strong>{g.concepto}</strong>
                <p className="social-muted">
                  {g.fecha} · Pagó{" "}
                  {detalle.miembros.find((m) => m.id === g.pagado_por)
                    ?.nombre_visible ?? "un miembro"}
                </p>
                {g.partes.map((p) => (
                  <p className="social-muted" key={p.usuario_id}>
                    @{p.nombre_usuario}: {p.monto} {detalle.moneda}
                    {p.recibio_residuo === true
                      ? " · incluye 0,01 de redondeo"
                      : ""}
                  </p>
                ))}
              </div>
              <strong>
                {g.monto} {detalle.moneda}
              </strong>
            </div>
          ))
        )}
      </section>

      <section className="form-card social-wide">
        <h2 className="form-title">Balances</h2>
        <p className="social-muted">Positivo: le deben. Negativo: debe.</p>
        {detalle.balances.map((b) => {
          const esNegativo = b.balance.startsWith("-");
          const esCero = Number(b.balance) === 0;
          const claseBalance = esCero
            ? ""
            : esNegativo
              ? "amount-negative"
              : "amount-positive";
          return (
            <div className="social-row" key={b.usuario_id}>
              <div>
                <strong>{b.nombre_visible}</strong>
                <p className="social-muted">
                  Pagó {b.pagado} · Le corresponde {b.corresponde}
                </p>
              </div>
              <strong className={claseBalance}>
                {b.balance} {detalle.moneda}
              </strong>
            </div>
          );
        })}
      </section>

      <SimplificarDeudas
        key={JSON.stringify([usuarioId, detalle.id, detalle.balances])}
        grupoId={detalle.id}
        ocupado={ocupado}
        ejecutar={ejecutar}
      />

      <details className="form-card social-wide" key={detalle.id}>
        <summary>Exportar resumen de {detalle.nombre}</summary>

        <p>El resumen incluye los gastos, las partes y los balances.</p>

        <form
          onSubmit={(e) => {
            e.preventDefault();
            if (ocupado) return;

            const campos = new FormData(e.currentTarget);
            const valor = campos.get("ruta");
            const ruta = typeof valor === "string" ? valor : "";
            const grupo = detalle.id;

            void ejecutar(async () => {
              const resp = await llamarSocial<{ ruta: string }>(
                "exportar_resumen_grupo",
                { id: grupo, ruta },
              );
              onAviso(`Se guardó en ${resp.ruta}`);
            });
          }}
        >
          <label className="form-label">
            ¿Dónde quieres guardarlo?
            <input
              name="ruta"
              type="text"
              className="form-control"
              disabled={ocupado}
            />
          </label>

          <small>
            Puedes dejar este campo vacío para guardarlo en informes. Si no,
            escribe la ruta completa del archivo .csv.
          </small>

          <p>El archivo se guarda sin cifrar.</p>

          <p>
            Formato UTF-8, separado por punto y coma (;). Los montos llevan
            punto decimal.
          </p>

          <p>Debes tener conexión para exportar.</p>

          <button
            className="btn btn-primary social-submit"
            disabled={ocupado}
            type="submit"
          >
            {ocupado ? "Guardando..." : "Guardar CSV"}
          </button>
        </form>
      </details>
    </div>
  );
}
