"use client";

import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useRef, useState } from "react";

import { agruparActivas, contarDuplicadas, contarSubcategorias, listarArchivadas, type CategoriaArchivada, } from "@/lib/categorias";
import type {
  Categoria,
  CategoriaConHijas,
  CategoriaNodo,
  ErrorDominio,
  TipoCategoria,
} from "@/lib/tipos";
import { normalizarError } from "@/lib/utilidades";

// TEMPORAL: pon true para probar todos los flujos sin backend (datos en memoria).
const MOSTRAR_EJEMPLO = true;

const nodo = (
  id: string,
  nombre: string,
  tipo: TipoCategoria,
  padreId: string | null,
): CategoriaNodo => ({
  id,
  nombre,
  tipo,
  padreId,
  archivada: false,
  hermanaDuplicada: false,
});

let ejemploDatos: CategoriaNodo[] = [
  nodo("g1", "Alimentación", "gasto", null),
  nodo("g1a", "Mercado", "gasto", "g1"),
  nodo("g1b", "Restaurantes", "gasto", "g1"),
  nodo("g1c", "Mercado", "gasto", "g1"), // duplicada (como tras una sincronización)
  nodo("g2", "Transporte", "gasto", null),
  nodo("g3", "Otros gastos", "gasto", null),
  { ...nodo("g4", "Gimnasio", "gasto", null), archivada: true },
  { ...nodo("g2a", "Taxi", "gasto", "g2"), archivada: true },
  nodo("i1", "Salario", "ingreso", null),
  nodo("i1a", "Bono", "ingreso", "i1"),
  { ...nodo("i2", "Freelance antiguo", "ingreso", null), archivada: true },
];

// TEMPORAL: imita el cálculo que luego hará Rust. Solo cuentan las activas del mismo nivel.
function recalcularDuplicadas(lista: CategoriaNodo[]): CategoriaNodo[] {
  return lista.map((n) => ({
    ...n,
    hermanaDuplicada:
      !n.archivada &&
      lista.some(
        (o) =>
          o.id !== n.id &&
          !o.archivada &&
          o.tipo === n.tipo &&
          o.padreId === n.padreId &&
          o.nombre.trim().toLowerCase() === n.nombre.trim().toLowerCase(),
      ),
  }));
}

// TEMPORAL: imita las reglas que luego aplicará el núcleo Rust.
// Rechaza eliminar: categorías con subcategorías, y «Restaurantes» y «Transporte» (con movimientos).
function simularComando(comando: string, args: Record<string, unknown>): void {
  const falla = (campo: string, mensaje: string): never => {
    throw { campo, mensaje };
  };
  const nombreLimpio = String(args.nombre ?? "").trim();
  const validarNombre = (tipo: TipoCategoria, padreId: string | null, idPropio?: string) => {
    if (!nombreLimpio) falla("nombre", "El nombre no puede estar vacío.");
    const repetido = ejemploDatos.some(
      (n) =>
        n.id !== idPropio &&
        !n.archivada &&
        n.tipo === tipo &&
        n.padreId === padreId &&
        n.nombre.toLowerCase() === nombreLimpio.toLowerCase(),
    );
    if (repetido) falla("nombre", "Ya existe una categoría con ese nombre en este nivel.");
  };
  const buscar = (id: unknown) => ejemploDatos.find((n) => n.id === id);

  if (comando === "crear_categoria") {
    const tipo = args.tipo as TipoCategoria;
    validarNombre(tipo, null);
    ejemploDatos.push(nodo(`n${Date.now()}`, nombreLimpio, tipo, null));
  } else if (comando === "crear_subcategoria") {
    const padre = buscar(args.padreId);
    if (!padre) return falla("categoria", "La categoría padre no existe.");
    validarNombre(padre.tipo, padre.id);
    ejemploDatos.push(nodo(`n${Date.now()}`, nombreLimpio, padre.tipo, padre.id));
  } else if (comando === "renombrar_categoria") {
    const n = buscar(args.categoriaId);
    if (!n) return falla("categoria", "La categoría no existe.");
    validarNombre(n.tipo, n.padreId, n.id);
    n.nombre = nombreLimpio;
  } else if (comando === "archivar_categoria") {
    ejemploDatos = ejemploDatos.map((n) =>
      n.id === args.categoriaId || n.padreId === args.categoriaId
        ? { ...n, archivada: true }
        : n,
    );
  } else if (comando === "eliminar_categoria") {
    const n = buscar(args.categoriaId);
    if (!n) return falla("categoria", "La categoría no existe.");
    if (ejemploDatos.some((h) => h.padreId === n.id))
      falla("categoria", "Tiene subcategorías.");
    if (n.id === "g1b" || n.id === "g2")
      falla("categoria", "Tiene movimientos registrados.");
    ejemploDatos = ejemploDatos.filter((x) => x.id !== n.id);
  }
}

async function ejecutar(
  comando: string,
  args: Record<string, unknown>,
): Promise<void> {
  if (MOSTRAR_EJEMPLO) {
    simularComando(comando, args);
    return;
  }
  await invoke(comando, args);
}

// TEMPORAL: mientras no exista "listar_categorias_gestion", se usa la lista plana actual.
function desdeCategoriasPlanas(lista: Categoria[]): CategoriaNodo[] {
  return lista.map((c) => nodo(`${c.tipo}:${c.nombre}`, c.nombre, c.tipo, null));
}

async function leerCategorias(): Promise<CategoriaNodo[]> {
    if (MOSTRAR_EJEMPLO) return recalcularDuplicadas(ejemploDatos);
  try {
    return await invoke<CategoriaNodo[]>("listar_categorias_gestion");
  } catch {
    return desdeCategoriasPlanas(await invoke<Categoria[]>("listar_categorias"));
  }
}

interface Renombrando {
  id: string;
  nombre: string;
}

interface Acciones {
  ocupado: boolean;
  renombrando: Renombrando | null;
  errorRenombrar: ErrorDominio | null;
  onNuevaSub: (padre: CategoriaNodo) => void;
  onIniciarRenombrar: (n: CategoriaNodo) => void;
  onCambiarNombre: (valor: string) => void;
  onGuardarRenombrar: () => void;
  onCancelarRenombrar: () => void;
  onArchivar: (n: CategoriaNodo) => void;
  onEliminar: (n: CategoriaNodo) => void;
}

function FilaCategoria({
  nodo: n,
  meta,
  esSub,
  esGasto,
  acciones,
}: {
  nodo: CategoriaNodo;
  meta: string;
  esSub: boolean;
  esGasto: boolean;
  acciones: Acciones;
}) {
  const editando = acciones.renombrando?.id === n.id;

  return (
    <article className={`account-card ${esSub ? "account-card-sub" : ""}`}>
      <div className="account-card-leading">
        {esSub ? (
          <span className="subcategoria-marca" aria-hidden="true">
            ↳
          </span>
        ) : (
          <span
            className={`movement-icon ${esGasto ? "movement-icon-negative" : "movement-icon-positive"}`}
            aria-hidden="true"
          >
            {esGasto ? "↓" : "↑"}
          </span>
        )}
        <div className="account-card-info">
          {editando && acciones.renombrando ? (
            <>
              <form
                className="inline-input-row"
                onSubmit={(e) => {
                  e.preventDefault();
                  acciones.onGuardarRenombrar();
                }}
              >
                <input
                  type="text"
                  aria-label={`Nuevo nombre para ${n.nombre}`}
                  value={acciones.renombrando.nombre}
                  onChange={(e) => acciones.onCambiarNombre(e.target.value)}
                  className={`form-control ${acciones.errorRenombrar ? "input-error" : ""}`}
                  autoFocus
                />
                <button
                  type="submit"
                  className="btn btn-primary btn-sm"
                  disabled={acciones.ocupado}
                >
                  Guardar
                </button>
                <button
                  type="button"
                  className="btn btn-ghost btn-sm"
                  onClick={acciones.onCancelarRenombrar}
                >
                  Cancelar
                </button>
              </form>
              {acciones.errorRenombrar && (
                <span className="field-hint categoria-error" role="alert">
                  Revisa el campo «{acciones.errorRenombrar.campo}»:{" "}
                  {acciones.errorRenombrar.mensaje}
                </span>
              )}
            </>
          ) : (
            <>
                            <div className="account-name-row">
                <span className="account-name">{n.nombre}</span>
                {!esSub && (
                  <span className={`badge ${esGasto ? "badge-gasto" : "badge-ingreso"}`}>
                    {esGasto ? "Gasto" : "Ingreso"}
                  </span>
                )}
                {n.hermanaDuplicada && (
                  <span className="badge badge-duplicada">Nombre duplicado</span>
                )}
              </div>
              <span className="account-meta text-normal">{meta}</span>
              {n.hermanaDuplicada && (
                <span className="field-hint">
                  Otra hermana tiene este mismo nombre. Renombra o archiva una
                  de las dos.
                </span>
              )}
            </>
          )}
        </div>
      </div>

      {!editando && (
        <div className="acciones-grupo">
          {!esSub && (
            <button
              type="button"
              className="btn btn-secondary btn-xs"
              disabled={acciones.ocupado}
              onClick={() => acciones.onNuevaSub(n)}
            >
              + Subcategoría
            </button>
          )}
          <button
            type="button"
            className="btn btn-secondary btn-xs"
            disabled={acciones.ocupado}
            onClick={() => acciones.onIniciarRenombrar(n)}
          >
            Renombrar
          </button>
          <button
            type="button"
            className="btn btn-secondary btn-xs"
            disabled={acciones.ocupado}
            onClick={() => acciones.onArchivar(n)}
          >
            Archivar
          </button>
          <button
            type="button"
            className="btn btn-danger btn-xs"
            disabled={acciones.ocupado}
            onClick={() => acciones.onEliminar(n)}
          >
            Eliminar
          </button>
        </div>
      )}
    </article>
  );
}

function BloqueTipo({
  tipo,
  grupos,
  acciones,
}: {
  tipo: TipoCategoria;
  grupos: CategoriaConHijas[];
  acciones: Acciones;
}) {
  const esGasto = tipo === "gasto";
  const titulo = esGasto ? "Gastos" : "Ingresos";

  return (
    <section className="section-block" aria-label={`Categorías de ${titulo.toLowerCase()}`}>
      <div className="section-header-bar">
        <h2 className="section-title">
          {titulo} ({grupos.length})
        </h2>
      </div>

      {grupos.length === 0 ? (
        <div className="empty-state">
          <p className="empty-title">Sin categorías de {titulo.toLowerCase()}</p>
          <p className="empty-description">
            Aún no hay categorías activas de este tipo.
          </p>
        </div>
      ) : (
        <div className="accounts-list">
          {grupos.map(({ categoria, subcategorias }) => (
            <div key={categoria.id} className="categoria-grupo">
              <FilaCategoria
                nodo={categoria}
                esSub={false}
                esGasto={esGasto}
                acciones={acciones}
                meta={`Categoría · ${
                  subcategorias.length === 0
                    ? "sin subcategorías"
                    : `${subcategorias.length} ${subcategorias.length === 1 ? "subcategoría" : "subcategorías"}`
                }`}
              />

              {subcategorias.length > 0 && (
                <div className="subcategoria-lista">
                  {subcategorias.map((sub) => (
                    <FilaCategoria
                      key={sub.id}
                      nodo={sub}
                      esSub
                      esGasto={esGasto}
                      acciones={acciones}
                      meta={`Subcategoría de ${categoria.nombre}`}
                    />
                  ))}
                </div>
              )}
            </div>
          ))}
        </div>
      )}
    </section>
  );
}

function BloqueArchivadas({ archivadas }: { archivadas: CategoriaArchivada[] }) {
  return (
    <section className="section-block" aria-label="Categorías archivadas">
      <div className="section-header-bar">
        <h2 className="section-title">Archivadas ({archivadas.length})</h2>
      </div>
      <p className="form-subtitle">
        Ya no se ofrecen al registrar movimientos nuevos. Los movimientos
        anteriores conservan su categoría.
      </p>

      {archivadas.length === 0 ? (
        <div className="empty-state">
          <p className="empty-title">No hay categorías archivadas</p>
          <p className="empty-description">
            Cuando archives una categoría o subcategoría, aparecerá aquí.
          </p>
        </div>
      ) : (
        <div className="accounts-list">
          {archivadas.map(({ nodo: n, padreNombre }) => (
            <article key={n.id} className="account-card account-card-archivada">
              <div className="account-card-info">
                <div className="account-name-row">
                  <span className="account-name">{n.nombre}</span>
                  <span className={`badge ${n.tipo === "gasto" ? "badge-gasto" : "badge-ingreso"}`}>
                    {n.tipo === "gasto" ? "Gasto" : "Ingreso"}
                  </span>
                  <span className="badge">Archivada</span>
                </div>
                <span className="account-meta text-normal">
                  {padreNombre === null
                    ? "Categoría"
                    : `Subcategoría de ${padreNombre}`}
                </span>
              </div>
            </article>
          ))}
        </div>
      )}
    </section>
  );
}

export default function PantallaCategorias() {
  const [nodos, setNodos] = useState<CategoriaNodo[]>([]);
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
  const [errorRenombrar, setErrorRenombrar] = useState<ErrorDominio | null>(null);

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

  const abrirFormulario = (tipo: TipoCategoria, padre: CategoriaNodo | null) => {
    setFormulario({ tipo: padre ? padre.tipo : tipo, padre });
    setNombreNuevo("");
    setErrorForm(null);
    setRechazo(null);
    setRenombrando(null);
  };

  const guardarNueva = (e: React.FormEvent) => {
    e.preventDefault();
    if (!formulario) return;
    void conBloqueo(async () => {
      setErrorForm(null);
      try {
        if (formulario.padre) {
          await ejecutar("crear_subcategoria", {
            nombre: nombreNuevo,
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
        await ejecutar("renombrar_categoria", {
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

  const archivar = (n: CategoriaNodo) => {
    void conBloqueo(async () => {
      setErrorAccion(null);
      try {
        await ejecutar("archivar_categoria", { categoriaId: n.id });
        setRechazo(null);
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
        await ejecutar("eliminar_categoria", { categoriaId: n.id });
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
    onNuevaSub: (padre) => abrirFormulario(padre.tipo, padre),
    onIniciarRenombrar: (n) => {
      setFormulario(null);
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
  };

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
              <button type="submit" className="btn btn-primary" disabled={ocupado}>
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
          <div className="categorias-columnas">
            <BloqueTipo tipo="gasto" grupos={gastos} acciones={acciones} />
            <BloqueTipo tipo="ingreso" grupos={ingresos} acciones={acciones} />
          </div>
          <BloqueArchivadas archivadas={archivadas} />
        </>
      )}
    </main>
  );
}