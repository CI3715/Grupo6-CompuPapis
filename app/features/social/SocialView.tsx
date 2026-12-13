"use client";

import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useState } from "react";

import {
  guardarCategoriaGrupo,
  obtenerCategoriaGrupo,
} from "@/lib/servicio-entrega9";
import {
  claveCacheGrupos,
  guardarCacheSocial,
  leerCacheSocial,
  versionCacheSocial,
} from "@/lib/social-cache";
import type {
  Categoria,
  Cuenta,
  GastoEnCola,
  PendienteAplicar,
} from "@/lib/tipos";

import DetalleGrupoSocial from "./DetalleGrupoSocial";
import SeccionAmigos from "./SeccionAmigos";
import SeccionGruposLista from "./SeccionGruposLista";
import {
  errorTextoSocial,
  llamarSocial,
  type Amistades,
  type Detalle,
  type Grupos,
  type SeccionSocial,
} from "./tipos";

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
  const [seccion, setSeccion] = useState<SeccionSocial>("amigos");
  const [amistades, setAmistades] = useState<Amistades | null>(null);
  const [grupos, setGrupos] = useState<Grupos | null>(null);
  const [detalle, setDetalle] = useState<Detalle | null>(null);
  const [error, setError] = useState("");
  const [aviso, setAviso] = useState("");
  const [ocupado, setOcupado] = useState(false);
  const [cargandoInicial, setCargandoInicial] = useState(true);
  const [cuentaGrupo, setCuentaGrupo] = useState("");
  const [categoriaGrupo, setCategoriaGrupo] = useState<string | null>(null);
  const [pendientes, setPendientes] = useState<PendienteAplicar[]>([]);
  const [cola, setCola] = useState<GastoEnCola[]>([]);
  const [confirmarDatosAnteriores, setConfirmarDatosAnteriores] =
    useState(false);

  const claveCache = claveCacheGrupos(usuarioId);

  const cargar = useCallback(async () => {
    const version = versionCacheSocial();
    const [a, g] = await Promise.all([
      llamarSocial<Amistades>("listar_amistades"),
      llamarSocial<Grupos>("listar_grupos"),
    ]);
    setAmistades(a);
    setGrupos(g);
    guardarCacheSocial(() => localStorage, claveCache, g, version);
  }, [claveCache]);

  useEffect(() => {
    if (!sesion) return;
    let activo = true;
    const version = versionCacheSocial();
    Promise.all([
      llamarSocial<Amistades>("listar_amistades"),
      llamarSocial<Grupos>("listar_grupos"),
    ])
      .then(([a, g]) => {
        if (activo) {
          setAmistades(a);
          setGrupos(g);
          guardarCacheSocial(() => localStorage, claveCache, g, version);
        }
      })
      .catch((e: unknown) => {
        if (activo) {
          if (
            typeof e === "object" &&
            e !== null &&
            "campo" in e &&
            e.campo === "sesion"
          )
            onSesionVencida();
          else {
            const guardados = leerCacheSocial<Grupos>(
              () => localStorage,
              claveCache,
            );
            if (guardados) setGrupos(guardados);
            setError(errorTextoSocial(e));
          }
        }
      })
      .finally(() => {
        if (activo) setCargandoInicial(false);
      });
    return () => {
      activo = false;
    };
  }, [sesion, onSesionVencida, claveCache]);

  const cargarLocal = useCallback(async () => {
    const [p, c] = await Promise.all([
      invoke<PendienteAplicar[]>("listar_pendientes_aplicar"),
      invoke<GastoEnCola[]>("listar_cola_gastos"),
    ]);
    setPendientes(p);
    setCola(c);
  }, []);

  useEffect(() => {
    if (!sesion) return;
    let activo = true;
    queueMicrotask(() => {
      if (activo) void cargarLocal().catch(() => undefined);
    });
    return () => {
      activo = false;
    };
  }, [sesion, ultimaSync, cargarLocal]);

  async function ejecutar(accion: () => Promise<void>, mensaje = "") {
    setOcupado(true);
    setError("");
    setAviso("");
    try {
      await accion();
      if (mensaje) setAviso(mensaje);
    } catch (e: unknown) {
      if (
        typeof e === "object" &&
        e !== null &&
        "campo" in e &&
        e.campo === "sesion"
      )
        onSesionVencida();
      else setError(errorTextoSocial(e));
    } finally {
      setOcupado(false);
    }
  }

  async function abrir(id: string) {
    const version = versionCacheSocial();
    const claveDetalle = claveCacheGrupos(usuarioId, id);
    try {
      const datos = await llamarSocial<Detalle>("detalle_grupo", { id });
      guardarCacheSocial(() => localStorage, claveDetalle, datos, version);
      setDetalle(datos);
    } catch (err) {
      if (
        typeof err === "object" &&
        err !== null &&
        "campo" in err &&
        err.campo === "sesion"
      )
        throw err;
      const guardado = leerCacheSocial<Detalle>(
        () => localStorage,
        claveDetalle,
      );
      if (!guardado) throw err;
      setDetalle(guardado);
      setAviso(
        "Mostrando datos guardados del grupo. Los cambios se enviarán al recuperar la conexión.",
      );
    }
    setCuentaGrupo(
      (await invoke<string | null>("obtener_cuenta_grupo", { grupoId: id })) ??
        "",
    );
    setCategoriaGrupo(await obtenerCategoriaGrupo(usuarioId, id));
  }

  async function elegirCuenta(grupoId: string, cuentaId: string) {
    await invoke("elegir_cuenta_grupo", { grupoId, cuentaId });
    setCuentaGrupo(cuentaId);
    await cargarLocal();
    await alCambiarLibro();
  }

  async function elegirCategoriaDeGrupo(
    grupoId: string,
    categoria: string | null,
  ) {
    const guardada = await guardarCategoriaGrupo(usuarioId, grupoId, categoria);
    setCategoriaGrupo(guardada);
  }

  const esAdmin = Boolean(
    detalle && grupos?.grupos.find((g) => g.id === detalle.id)?.es_admin,
  );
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
          <button
            className="btn btn-primary"
            type="button"
            onClick={iniciarSesion}
          >
            Iniciar sesión
          </button>
        </section>
      ) : (
        <>
          <nav
            className="social-tabs"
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

          {seccion === "grupos" && pendientes.length > 0 && (
            <section className="form-card">
              <h2 className="form-title">Partes pendientes de aplicar</h2>
              <p className="social-notice" role="status">
                Estas partes llegaron de tus grupos, pero aún no elegiste la
                cuenta donde aplicarlas. Abre el grupo y elige una cuenta: se
                aplicarán en cuanto la elijas.
              </p>
              {pendientes.map((p) => (
                <div className="social-row" key={p.id}>
                  <div>
                    <strong>
                      {nombreGrupo(p.grupo_id)} · {p.concepto}
                    </strong>
                    <p className="social-muted">
                      {p.fecha}
                      {p.recibio_residuo ? " · incluye 0,01 de redondeo" : ""}
                    </p>
                  </div>
                  <strong>
                    {p.monto_parte} {p.moneda}
                  </strong>
                </div>
              ))}
            </section>
          )}

          {seccion === "grupos" && cola.length > 0 && (
            <section className="form-card">
              <h2 className="form-title">Gastos en cola</h2>
              {cola.map((g) =>
                g.estado === "rechazado" ? (
                  <div className="error-alert" role="alert" key={g.clave}>
                    <div>
                      <strong>No se pudo enviar «{g.concepto}»: </strong>
                      <span>
                        {g.motivo ?? "El servidor rechazó la operación."}
                      </span>
                    </div>
                    <button
                      type="button"
                      className="btn btn-ghost"
                      disabled={ocupado}
                      onClick={() =>
                        void ejecutar(async () => {
                          await invoke("descartar_rechazo", { clave: g.clave });
                          await cargarLocal();
                        })
                      }
                    >
                      Entendido
                    </button>
                  </div>
                ) : (
                  <div className="social-row" key={g.clave}>
                    <div>
                      <strong>{g.concepto}</strong>
                      <p className="social-muted">Pendiente de envío</p>
                    </div>
                    <strong>{g.monto}</strong>
                  </div>
                ),
              )}
            </section>
          )}

          {seccion === "amigos" ? (
            <SeccionAmigos
              amistades={amistades}
              cargandoInicial={cargandoInicial}
              ocupado={ocupado}
              ejecutar={ejecutar}
              recargar={cargar}
            />
          ) : detalle ? (
            <DetalleGrupoSocial
              key={detalle.id}
              usuarioId={usuarioId}
              detalle={detalle}
              esAdmin={esAdmin}
              amistades={amistades}
              cuentas={cuentas}
              categorias={categorias}
              cuentaGrupo={cuentaGrupo}
              categoriaGrupo={categoriaGrupo}
              ocupado={ocupado}
              ejecutar={ejecutar}
              onVolverGrupos={() => setDetalle(null)}
              onElegirCuenta={elegirCuenta}
              onElegirCategoria={elegirCategoriaDeGrupo}
              onActualizarDetalle={(actualizado) =>
                setDetalle((actual) =>
                  actual?.id === detalle.id ? actualizado : actual,
                )
              }
              onSesionVencida={onSesionVencida}
              onCargarLocal={cargarLocal}
              onSincronizar={sincronizar}
              onError={setError}
              onAviso={setAviso}
            />
          ) : (
            <SeccionGruposLista
              grupos={grupos}
              cargandoInicial={cargandoInicial}
              ocupado={ocupado}
              ejecutar={ejecutar}
              recargar={cargar}
              onAbrirGrupo={abrir}
            />
          )}
        </>
      )}
    </main>
  );
}
