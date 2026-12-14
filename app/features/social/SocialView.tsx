"use client";

import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";

import BannersSyncGrupos from "@/features/social/components/BannersSyncGrupos";
import DetalleGrupo from "@/features/social/components/DetalleGrupo";
import FormularioCrearGrupo from "@/features/social/components/FormularioCrearGrupo";
import ListaGrupos from "@/features/social/components/ListaGrupos";
import SeccionAmigos from "@/features/social/components/SeccionAmigos";
import type { Detalle, Usuario } from "@/features/social/types";
import type { Categoria, Cuenta } from "@/lib/tipos";

import { llamarSocial, useSocial } from "./useSocial";

interface SocialViewProps {
  usuarioId: string;
  volver: () => void;
  sesion: boolean;
  iniciarSesion: () => void;
  sesionVencida: boolean;
  onSesionVencida: () => void;
  cuentas: Cuenta[];
  categorias?: Categoria[];
  sincronizar: () => Promise<void>;
  ultimaSync: string | null;
  alCambiarLibro: () => Promise<void>;
}

export default function SocialView({
  usuarioId,
  volver,
  sesion,
  iniciarSesion,
  sesionVencida,
  onSesionVencida,
  cuentas,
  categorias = [],
  sincronizar,
  ultimaSync,
  alCambiarLibro,
}: SocialViewProps) {
  const {
    seccion,
    setSeccion,
    amistades,
    grupos,
    detalle,
    setDetalle,
    monedasDisponibles,
    error,
    setError,
    aviso,
    setAviso,
    ocupado,
    cargandoInicial,
    cuentaGrupo,
    categoriaGrupo,
    pendientes,
    cola,
    confirmarDatosAnteriores,
    setConfirmarDatosAnteriores,
    cargar,
    cargarLocal,
    ejecutar,
    abrir,
    elegirCuenta,
    elegirCategoriaDeGrupo,
  } = useSocial({
    usuarioId,
    sesion,
    ultimaSync,
    onSesionVencida,
    alCambiarLibro,
  });

  const [mostrarCrearGrupo, setMostrarCrearGrupo] = useState(false);

  const admin =
    detalle && grupos?.grupos.find((g) => g.id === detalle.id)?.es_admin;
  const nombreGrupo = (id: string) =>
    grupos?.grupos.find((g) => g.id === id)?.nombre ?? "Grupo";

  return (
    <main className="page-view">
      <section className="hero-card" aria-label="Amigos y grupos">
        <div className="hero-top">
          <div>
            <span className="hero-eyebrow">Cuentas Claras • Compartido</span>
            <h1 className="hero-title">Amigos y grupos</h1>
            <p className="hero-subtitle">
              Divide gastos con tus amigos y sincroniza tus partes en tus
              cuentas personales.
            </p>
          </div>
          <button
            className="btn btn-hero btn-sm"
            type="button"
            onClick={volver}
          >
            ← Mis cuentas
          </button>
        </div>
      </section>

      {!sesion ? (
        <section className="form-card">
          <h2 className="form-title">
            {sesionVencida ? "Tu sesión venció" : "Comparte con tus amigos"}
          </h2>
          <p className="social-muted">
            Inicia sesión para gestionar amistades y grupos. Tus cuentas
            personales siguen disponibles sin conexión.
          </p>
          <div className="form-actions form-actions-spaced">
            <button
              className="btn btn-primary"
              type="button"
              onClick={iniciarSesion}
            >
              Iniciar sesión
            </button>
          </div>
        </section>
      ) : (
        <>
          <nav
            className="social-tabs social-tabs-centered"
            role="tablist"
            aria-label="Secciones compartidas"
          >
            <button
              type="button"
              role="tab"
              aria-selected={seccion === "amigos"}
              className={`btn btn-sm ${seccion === "amigos" ? "btn-primary" : "btn-ghost"}`}
              onClick={() => {
                setSeccion("amigos");
                setDetalle(null);
                setMostrarCrearGrupo(false);
              }}
            >
              Amigos
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={seccion === "grupos"}
              className={`btn btn-sm ${seccion === "grupos" ? "btn-primary" : "btn-ghost"}`}
              onClick={() => setSeccion("grupos")}
            >
              Grupos
            </button>
          </nav>

          {error && (
            <div className="error-alert" role="alert">
              <p>{error}</p>
              {error.includes("sin usuario identificado") && (
                <div>
                  <label className="checkbox-row">
                    <input
                      type="checkbox"
                      checked={confirmarDatosAnteriores}
                      onChange={(e) =>
                        setConfirmarDatosAnteriores(e.target.checked)
                      }
                    />
                    <span>
                      Confirmo que los datos anteriores de sincronización
                      pertenecen a mi usuario actual.
                    </span>
                  </label>
                  <button
                    type="button"
                    className="btn btn-secondary btn-sm mt-sm"
                    disabled={!confirmarDatosAnteriores || ocupado}
                    onClick={() =>
                      void ejecutar(async () => {
                        await invoke("vincular_datos_anteriores");
                        setConfirmarDatosAnteriores(false);
                        await cargar();
                        await cargarLocal();
                        await sincronizar();
                      }, "Datos anteriores vinculados.")
                    }
                  >
                    Vincular mis datos anteriores
                  </button>
                </div>
              )}
              {!amistades && !grupos && !cargandoInicial && (
                <button
                  type="button"
                  className="btn btn-secondary btn-sm"
                  disabled={ocupado}
                  onClick={() => void ejecutar(cargar)}
                >
                  Reintentar
                </button>
              )}
            </div>
          )}

          {aviso && (
            <p role="status" className="social-notice">
              {aviso}
            </p>
          )}

          {seccion === "grupos" && (
            <BannersSyncGrupos
              pendientes={pendientes}
              cola={cola}
              ocupado={ocupado}
              obtenerNombreGrupo={nombreGrupo}
              onDescartarRechazo={(clave) =>
                void ejecutar(async () => {
                  await invoke("descartar_rechazo", { clave });
                  await cargarLocal();
                })
              }
            />
          )}

          {seccion === "amigos" ? (
            <SeccionAmigos
              amistades={amistades}
              cargandoInicial={cargandoInicial}
              ocupado={ocupado}
              onBuscarUsuario={async (usuario) => {
                let resultado!: Usuario;
                await ejecutar(async () => {
                  resultado = await llamarSocial<Usuario>("buscar_usuario", {
                    usuario,
                  });
                });
                return resultado;
              }}
              onInvitarAmistad={async (nombre_usuario) => {
                await ejecutar(async () => {
                  await llamarSocial("invitar_amistad", { nombre_usuario });
                  await cargar();
                }, "Solicitud enviada.");
              }}
              onEliminarAmistad={async (id) => {
                await ejecutar(async () => {
                  await llamarSocial("eliminar_amistad", { id });
                  await cargar();
                }, "Amistad eliminada.");
              }}
              onResponderAmistad={async (id, aceptar) => {
                await ejecutar(
                  async () => {
                    await llamarSocial("responder_amistad", { id, aceptar });
                    await cargar();
                  },
                  aceptar ? "Solicitud aceptada." : "Solicitud rechazada.",
                );
              }}
            />
          ) : detalle ? (
            <DetalleGrupo
              usuarioId={usuarioId}
              detalle={detalle}
              decimalesMoneda={
                monedasDisponibles.find((m) => m.codigo === detalle.moneda)
                  ?.decimales ?? 8
              }
              esAdmin={Boolean(admin)}
              amistades={amistades}
              cuentas={cuentas}
              categorias={categorias}
              cuentaGrupo={cuentaGrupo}
              categoriaGrupo={categoriaGrupo}
              ocupado={ocupado}
              onVolver={() => setDetalle(null)}
              ejecutar={ejecutar}
              onInvitarGrupo={async (grupoId, amigoId) => {
                await llamarSocial("invitar_grupo", {
                  id: grupoId,
                  usuario_id: amigoId,
                });
              }}
              onElegirCuenta={elegirCuenta}
              onElegirCategoria={elegirCategoriaDeGrupo}
              onRegistrarGasto={async (grupoId, datos) => {
                let resultado: { pendiente?: boolean };
                try {
                  resultado = await llamarSocial<{ pendiente?: boolean }>(
                    "registrar_gasto",
                    { id: grupoId, ...datos },
                  );
                } catch (e: unknown) {
                  if (
                    typeof e === "object" &&
                    e !== null &&
                    "campo" in e &&
                    e.campo === "sesion"
                  ) {
                    onSesionVencida();
                  }
                  throw e;
                }
                void cargarLocal().catch(() => undefined);
                void sincronizar();
                if (!resultado.pendiente) {
                  try {
                    const actualizado = await llamarSocial<Detalle>(
                      "detalle_grupo",
                      { id: grupoId },
                    );
                    setDetalle((actual) =>
                      actual?.id === grupoId ? actualizado : actual,
                    );
                  } catch {
                    setError(
                      "El gasto se guardó, pero no se pudo actualizar el grupo. Vuelve a abrirlo para consultar los datos.",
                    );
                  }
                }
                return resultado;
              }}
              onExportarResumen={async (grupoId, ruta) => {
                const resp = await llamarSocial<{ ruta: string }>(
                  "exportar_resumen_grupo",
                  { id: grupoId, ruta },
                );
                setAviso("Se guardó en " + resp.ruta);
              }}
            />
          ) : (
            <div className="social-grid">
              <ListaGrupos
                grupos={grupos}
                cargandoInicial={cargandoInicial}
                ocupado={ocupado}
                mostrarCrearGrupo={mostrarCrearGrupo}
                onToggleCrearGrupo={() =>
                  setMostrarCrearGrupo((actual) => !actual)
                }
                onAbrirGrupo={(id) => void ejecutar(() => abrir(id))}
                onResponderInvitacion={(id, aceptar) =>
                  void ejecutar(
                    async () => {
                      await llamarSocial("responder_grupo", { id, aceptar });
                      await cargar();
                    },
                    aceptar ? "Invitación aceptada." : "Invitación rechazada.",
                  )
                }
              >
                {mostrarCrearGrupo && (
                  <FormularioCrearGrupo
                    monedasDisponibles={monedasDisponibles}
                    ocupado={ocupado}
                    onCancelar={() => setMostrarCrearGrupo(false)}
                    onCrear={async (datos) => {
                      await ejecutar(async () => {
                        await llamarSocial("crear_grupo", datos);
                        await cargar();
                        setMostrarCrearGrupo(false);
                      }, "Grupo creado.");
                    }}
                  />
                )}
              </ListaGrupos>
            </div>
          )}
        </>
      )}
    </main>
  );
}
