"use client";

import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useRef, useState } from "react";

import {
  agruparActivas,
  contarDuplicadas,
  contarSubcategorias,
  listarArchivadas,
} from "@/lib/categorias";
import type { CategoriaNodo, ErrorDominio, TipoCategoria } from "@/lib/tipos";
import { normalizarError } from "@/lib/utilidades";
import { useAppContext } from "@/app/AppProvider";
import DetalleCategoriaView from "@/features/categorias/DetalleCategoriaView";
import estilos from "@/features/categorias/Categorias.module.css";
import {
  BloqueTipo,
  BloqueArchivadas,
  type Acciones,
  type NuevaSubcategoria,
  type Renombrando,
} from "@/features/categorias/ListaCategorias";

async function ejecutar(
  comando: string,
  args: Record<string, unknown>,
): Promise<void> {
  await invoke(comando, args);
}

async function leerCategorias(): Promise<CategoriaNodo[]> {
  const categorias = await invoke<(CategoriaNodo & { duplicada: boolean })[]>(
    "listar_categorias_jerarquicas",
  );
  return categorias.map((c) => ({ ...c, hermanaDuplicada: c.duplicada }));
}

export default function PantallaCategorias() {
  const { irAPantalla } = useAppContext();
  const [nodos, setNodos] = useState<CategoriaNodo[]>([]);
  const [categoriaSeleccionadaId, setCategoriaSeleccionadaId] = useState<
    string | null
  >(null);
  const [cargando, setCargando] = useState(true);
  const [error, setError] = useState<ErrorDominio | null>(null);
  const [errorAccion, setErrorAccion] = useState<ErrorDominio | null>(null);

  const [formulario, setFormulario] = useState<{
    tipo: TipoCategoria;
    padre: CategoriaNodo | null;
  } | null>(null);
  const [nombreNuevo, setNombreNuevo] = useState("");
  const [errorForm, setErrorForm] = useState<ErrorDominio | null>(null);

  const [renombrando, setRenombrando] = useState<Renombrando | null>(null);
  const [errorRenombrar, setErrorRenombrar] = useState<ErrorDominio | null>(
    null,
  );

  const [nuevaSubcategoria, setNuevaSubcategoria] =
    useState<NuevaSubcategoria | null>(null);
  const [errorNuevaSub, setErrorNuevaSub] = useState<ErrorDominio | null>(null);

  const [rechazo, setRechazo] = useState<{
    nodo: CategoriaNodo;
    mensaje: string;
  } | null>(null);

  const [ocupado, setOcupado] = useState(false);
  const enCurso = useRef(false);

  const recargar = useCallback(async () => {
    try {
      setNodos(await leerCategorias());
    } catch (err: unknown) {
      setError(normalizarError(err));
    }
  }, []);

  useEffect(() => {
    let activo = true;
    leerCategorias()
      .then((lista) => {
        if (activo) setNodos(lista);
      })
      .catch((err: unknown) => {
        if (activo) setError(normalizarError(err));
      })
      .finally(() => {
        if (activo) setCargando(false);
      });
    return () => {
      activo = false;
    };
  }, []);

  const conBloqueo = async (fn: () => Promise<void>) => {
    if (enCurso.current) return;
    enCurso.current = true;
    setOcupado(true);
    try {
      await fn();
    } finally {
      enCurso.current = false;
      setOcupado(false);
    }
  };

  const abrirFormulario = (
    tipo: TipoCategoria,
    padre: CategoriaNodo | null,
  ) => {
    setFormulario({ tipo: padre ? padre.tipo : tipo, padre });
    setNombreNuevo("");
    setErrorForm(null);
    setRechazo(null);
    setRenombrando(null);
    setNuevaSubcategoria(null);
    setErrorNuevaSub(null);
  };

  const abrirNuevaSubInline = (padre: CategoriaNodo) => {
    setFormulario(null);
    setRechazo(null);
    setRenombrando(null);
    setErrorRenombrar(null);
    setErrorNuevaSub(null);
    setNuevaSubcategoria({ padreId: padre.id, nombre: "" });
  };

  const guardarNuevaSubInline = () => {
    if (!nuevaSubcategoria) return;
    const padre = nodos.find((x) => x.id === nuevaSubcategoria.padreId);
    if (!padre) {
      setNuevaSubcategoria(null);
      return;
    }
    void conBloqueo(async () => {
      setErrorNuevaSub(null);
      try {
        await ejecutar("crear_categoria_jerarquica", {
          nombre: nuevaSubcategoria.nombre,
          tipo: padre.tipo,
          padreId: padre.id,
        });
        setNuevaSubcategoria(null);
        await recargar();
      } catch (err: unknown) {
        setErrorNuevaSub(normalizarError(err));
      }
    });
  };

  const guardarNueva = (e: React.FormEvent) => {
    e.preventDefault();
    if (!formulario) return;
    void conBloqueo(async () => {
      setErrorForm(null);
      try {
        if (formulario.padre) {
          await ejecutar("crear_categoria_jerarquica", {
            nombre: nombreNuevo,
            tipo: formulario.tipo,
            padreId: formulario.padre.id,
          });
        } else {
          await ejecutar("crear_categoria", {
            nombre: nombreNuevo,
            tipo: formulario.tipo,
          });
        }
        setFormulario(null);
        setNombreNuevo("");
        await recargar();
      } catch (err: unknown) {
        setErrorForm(normalizarError(err));
      }
    });
  };

  const guardarRenombrar = () => {
    if (!renombrando) return;
    void conBloqueo(async () => {
      setErrorRenombrar(null);
      try {
        await ejecutar("renombrar_categoria_jerarquica", {
          categoriaId: renombrando.id,
          nombre: renombrando.nombre,
        });
        setRenombrando(null);
        await recargar();
      } catch (err: unknown) {
        setErrorRenombrar(normalizarError(err));
      }
    });
  };

  const cerrarEstadosDeCategoria = (categoriaId: string) => {
    setFormulario((actual) => {
      if (actual?.padre?.id === categoriaId) {
        setNombreNuevo("");
        setErrorForm(null);
        return null;
      }
      return actual;
    });
    setRenombrando((actual) => {
      if (actual?.id === categoriaId) {
        setErrorRenombrar(null);
        return null;
      }
      return actual;
    });
    setNuevaSubcategoria((actual) => {
      if (actual?.padreId === categoriaId) {
        setErrorNuevaSub(null);
        return null;
      }
      return actual;
    });
    setCategoriaSeleccionadaId((actual) =>
      actual === categoriaId ? null : actual,
    );
  };

  const archivar = (n: CategoriaNodo) => {
    void conBloqueo(async () => {
      setErrorAccion(null);
      try {
        await ejecutar("archivar_categoria_jerarquica", { categoriaId: n.id });
        setRechazo(null);
        cerrarEstadosDeCategoria(n.id);
        await recargar();
      } catch (err: unknown) {
        setErrorAccion(normalizarError(err));
      }
    });
  };

  const desarchivar = (n: CategoriaNodo) => {
    void conBloqueo(async () => {
      setErrorAccion(null);
      try {
        await ejecutar("desarchivar_categoria_jerarquica", {
          categoriaId: n.id,
        });
        await recargar();
      } catch (err: unknown) {
        setErrorAccion(normalizarError(err));
      }
    });
  };

  const eliminar = (n: CategoriaNodo) => {
    void conBloqueo(async () => {
      setErrorAccion(null);
      setRechazo(null);
      try {
        await ejecutar("eliminar_categoria_jerarquica", { categoriaId: n.id });
        cerrarEstadosDeCategoria(n.id);
        await recargar();
      } catch (err: unknown) {
        const e = normalizarError(err);
        if (e.campo === "general") setErrorAccion(e);
        else setRechazo({ nodo: n, mensaje: e.mensaje });
      }
    });
  };

  const acciones: Acciones = {
    ocupado,
    renombrando,
    errorRenombrar,
    nuevaSubcategoria,
    errorNuevaSub,
    onNuevaSub: abrirNuevaSubInline,
    onCambiarNombreSub: (valor) =>
      setNuevaSubcategoria((s) => (s ? { ...s, nombre: valor } : s)),
    onGuardarNuevaSub: guardarNuevaSubInline,
    onCancelarNuevaSub: () => {
      setNuevaSubcategoria(null);
      setErrorNuevaSub(null);
    },
    onIniciarRenombrar: (n) => {
      setFormulario(null);
      setNuevaSubcategoria(null);
      setErrorNuevaSub(null);
      setRechazo(null);
      setErrorRenombrar(null);
      setRenombrando({ id: n.id, nombre: n.nombre });
    },
    onCambiarNombre: (valor) =>
      setRenombrando((r) => (r ? { ...r, nombre: valor } : r)),
    onGuardarRenombrar: guardarRenombrar,
    onCancelarRenombrar: () => {
      setRenombrando(null);
      setErrorRenombrar(null);
    },
    onArchivar: archivar,
    onEliminar: eliminar,
    onVerDetalle: (n) => setCategoriaSeleccionadaId(n.id),
  };

  const categoriaSeleccionada = categoriaSeleccionadaId
    ? (nodos.find((x) => x.id === categoriaSeleccionadaId) ?? null)
    : null;
  if (categoriaSeleccionada) {
    const padreNombre = categoriaSeleccionada.padreId
      ? (nodos.find((x) => x.id === categoriaSeleccionada.padreId)?.nombre ??
        null)
      : null;
    return (
      <DetalleCategoriaView
        categoria={categoriaSeleccionada}
        padreNombre={padreNombre}
        onVolver={() => setCategoriaSeleccionadaId(null)}
        onIrInformeGastos={
          categoriaSeleccionada.tipo === "gasto"
            ? () => irAPantalla("informe")
            : undefined
        }
      />
    );
  }

  const gastos = agruparActivas(nodos, "gasto");
  const ingresos = agruparActivas(nodos, "ingreso");
  const totalCategorias = gastos.length + ingresos.length;
  const totalSub = contarSubcategorias(gastos) + contarSubcategorias(ingresos);
  const archivadas = [
    ...listarArchivadas(nodos, "gasto"),
    ...listarArchivadas(nodos, "ingreso"),
  ];
  const duplicadas = contarDuplicadas(nodos);
  return (
    <main className="page-view">
      <section className="hero-card" aria-label="Resumen de categorías">
        <div className="hero-top">
          <div>
            <span className="hero-eyebrow">Cuentas Claras • Local-First</span>
            <h1 className="hero-title">Categorías</h1>
            <p className="hero-subtitle">
              {cargando
                ? "Cargando categorías…"
                : totalCategorias === 0
                  ? "Todavía no hay categorías activas."
                  : `${totalCategorias} ${totalCategorias === 1 ? "categoría" : "categorías"} y ${totalSub} ${totalSub === 1 ? "subcategoría" : "subcategorías"} activas en este dispositivo`}
            </p>
          </div>
          <button
            type="button"
            className="btn btn-hero"
            onClick={() => abrirFormulario("gasto", null)}
          >
            + Nueva categoría
          </button>
        </div>
      </section>

      {error && (
        <div className="error-alert" role="alert">
          {error.mensaje}
        </div>
      )}

      {errorAccion && (
        <div className="error-alert" role="alert">
          <span>{errorAccion.mensaje}</span>
          <button
            type="button"
            className="btn btn-ghost btn-sm"
            onClick={() => setErrorAccion(null)}
          >
            Cerrar
          </button>
        </div>
      )}

      {rechazo && (
        <div className="warning-alert" role="alert">
          <div>
            <strong>No se puede eliminar «{rechazo.nodo.nombre}»: </strong>
            <span>{rechazo.mensaje}</span>
          </div>
          <p>
            Puedes archivarla: dejará de ofrecerse al registrar movimientos
            nuevos.
          </p>
          <div className="warning-alert-actions">
            <button
              type="button"
              className="btn btn-primary btn-sm"
              disabled={ocupado}
              onClick={() => archivar(rechazo.nodo)}
            >
              Archivar «{rechazo.nodo.nombre}»
            </button>
            <button
              type="button"
              className="btn btn-ghost btn-sm"
              onClick={() => setRechazo(null)}
            >
              Cancelar
            </button>
          </div>
        </div>
      )}

      {formulario && (
        <section className="form-card" aria-label="Crear categoría">
          <h2 className="form-title">
            {formulario.padre
              ? `Nueva subcategoría de ${formulario.padre.nombre}`
              : "Nueva categoría"}
          </h2>
          <p className="form-subtitle">
            {formulario.padre
              ? "La subcategoría hereda el tipo de su categoría."
              : "Elige si la categoría es de gastos o de ingresos."}
          </p>

          {errorForm && (
            <div className="error-alert" role="alert">
              <div className="error-alert-body">
                <strong aria-hidden="true">!</strong>
                <div>
                  <strong>Revisa el campo «{errorForm.campo}»: </strong>
                  <span>{errorForm.mensaje}</span>
                </div>
              </div>
            </div>
          )}

          <form onSubmit={guardarNueva}>
            <div className="form-row">
              <div>
                <label className="form-label" htmlFor="cat-tipo">
                  Tipo
                </label>
                <select
                  id="cat-tipo"
                  value={formulario.tipo}
                  disabled={Boolean(formulario.padre)}
                  onChange={(e) =>
                    setFormulario({
                      ...formulario,
                      tipo: e.target.value as TipoCategoria,
                    })
                  }
                  className="form-control"
                >
                  <option value="gasto">Gasto</option>
                  <option value="ingreso">Ingreso</option>
                </select>
              </div>
              <div>
                <label className="form-label" htmlFor="cat-nombre">
                  Nombre
                </label>
                <input
                  id="cat-nombre"
                  type="text"
                  value={nombreNuevo}
                  onChange={(e) => setNombreNuevo(e.target.value)}
                  placeholder={
                    formulario.padre ? "Ej: Mercado" : "Ej: Alimentación"
                  }
                  className={`form-control ${errorForm?.campo === "nombre" ? "input-error" : ""}`}
                />
              </div>
            </div>

            <div className="form-actions">
              <button
                type="button"
                className="btn btn-ghost"
                onClick={() => setFormulario(null)}
              >
                Cancelar
              </button>
              <button
                type="submit"
                className="btn btn-primary"
                disabled={ocupado}
              >
                Guardar
              </button>
            </div>
          </form>
        </section>
      )}

      {!cargando && !error && duplicadas > 0 && (
        <div className="warning-alert" role="status">
          <strong>
            {duplicadas === 1
              ? "Hay 1 categoría con nombre duplicado. "
              : `Hay ${duplicadas} categorías con nombre duplicado. `}
          </strong>
          <span>
            Pueden aparecer al sincronizar dos dispositivos que crearon la misma
            categoría. Están señaladas abajo: renombra o archiva una de cada
            par.
          </span>
        </div>
      )}

      {!cargando && !error && (
        <>
          <div className={estilos["categorias-columnas"]}>
            <BloqueTipo tipo="gasto" grupos={gastos} acciones={acciones} />
            <BloqueTipo tipo="ingreso" grupos={ingresos} acciones={acciones} />
          </div>
          <BloqueArchivadas
            archivadas={archivadas}
            ocupado={ocupado}
            onVerDetalle={(n) => setCategoriaSeleccionadaId(n.id)}
            onDesarchivar={desarchivar}
          />
        </>
      )}
    </main>
  );
}
