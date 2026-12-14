"use client";

import estilos from "./Categorias.module.css";
import type { CategoriaArchivada } from "@/lib/categorias";
import type {
  CategoriaConHijas,
  CategoriaNodo,
  ErrorDominio,
  TipoCategoria,
} from "@/lib/tipos";

export interface Renombrando {
  id: string;
  nombre: string;
}

export interface NuevaSubcategoria {
  padreId: string;
  nombre: string;
}

export interface Acciones {
  ocupado: boolean;
  renombrando: Renombrando | null;
  errorRenombrar: ErrorDominio | null;
  nuevaSubcategoria: NuevaSubcategoria | null;
  errorNuevaSub: ErrorDominio | null;
  onNuevaSub: (padre: CategoriaNodo) => void;
  onCambiarNombreSub: (valor: string) => void;
  onGuardarNuevaSub: () => void;
  onCancelarNuevaSub: () => void;
  onIniciarRenombrar: (n: CategoriaNodo) => void;
  onCambiarNombre: (valor: string) => void;
  onGuardarRenombrar: () => void;
  onCancelarRenombrar: () => void;
  onArchivar: (n: CategoriaNodo) => void;
  onEliminar: (n: CategoriaNodo) => void;
  onVerDetalle: (n: CategoriaNodo) => void;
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
    <article
      className={`account-card ${estilos["categoria-card"]} ${esSub ? "account-card-sub" : ""}`}
    >
      <div className={estilos["categoria-card-top"]}>
        {editando && acciones.renombrando ? (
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
            </div>
          </div>
        ) : (
          <button
            type="button"
            className={estilos["categoria-card-trigger"]}
            aria-label={`Ver ${esGasto ? "gastos" : "ingresos"} de ${n.nombre}`}
            onClick={() => acciones.onVerDetalle(n)}
          >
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
            <span className={estilos["categoria-card-text"]}>
              <span className={estilos["categoria-nombre-fila"]}>
                <span className={estilos["categoria-nombre"]}>{n.nombre}</span>
                {n.hermanaDuplicada && (
                  <span className={`badge ${estilos["badge-duplicada"]}`}>
                    Nombre duplicado
                  </span>
                )}
              </span>
              <span className="account-meta text-normal">{meta}</span>
              {n.hermanaDuplicada && (
                <span className="field-hint">
                  Otra hermana tiene este mismo nombre. Renombra o archiva una
                  de las dos.
                </span>
              )}
            </span>
          </button>
        )}

        {!esSub && !editando && (
          <span
            className={`badge ${esGasto ? "badge-gasto" : "badge-ingreso"} ${estilos["categoria-tipo-esquina"]}`}
          >
            {esGasto ? "Gasto" : "Ingreso"}
          </span>
        )}
      </div>

      {!editando && (
        <div className={`acciones-grupo ${estilos["categoria-acciones"]}`}>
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

export function BloqueTipo({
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
    <section
      className="section-block"
      aria-label={`Categorías de ${titulo.toLowerCase()}`}
    >
      <div className="section-header-bar">
        <h2 className="section-title">
          {titulo} ({grupos.length})
        </h2>
      </div>

      {grupos.length === 0 ? (
        <div className="empty-state">
          <p className="empty-title">
            Sin categorías de {titulo.toLowerCase()}
          </p>
          <p className="empty-description">
            Aún no hay categorías activas de este tipo.
          </p>
        </div>
      ) : (
        <div className="accounts-list">
          {grupos.map(({ categoria, subcategorias }) => (
            <div key={categoria.id} className={estilos["categoria-grupo"]}>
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

              {(subcategorias.length > 0 ||
                acciones.nuevaSubcategoria?.padreId === categoria.id) && (
                <div className={estilos["subcategoria-lista"]}>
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
                  {acciones.nuevaSubcategoria?.padreId === categoria.id && (
                    <article
                      className={`account-card account-card-sub ${estilos["subcategoria-form-card"]}`}
                      aria-label={`Nueva subcategoría de ${categoria.nombre}`}
                    >
                      <span className={estilos["subcategoria-form-titulo"]}>
                        ↳ Nueva subcategoría de {categoria.nombre}
                      </span>
                      <form
                        className="inline-input-row"
                        onSubmit={(e) => {
                          e.preventDefault();
                          acciones.onGuardarNuevaSub();
                        }}
                      >
                        <input
                          type="text"
                          aria-label={`Nombre de nueva subcategoría para ${categoria.nombre}`}
                          value={acciones.nuevaSubcategoria.nombre}
                          onChange={(e) =>
                            acciones.onCambiarNombreSub(e.target.value)
                          }
                          placeholder="Ej: Mercado"
                          className={`form-control ${acciones.errorNuevaSub ? "input-error" : ""}`}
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
                          onClick={acciones.onCancelarNuevaSub}
                        >
                          Cancelar
                        </button>
                      </form>
                      {acciones.errorNuevaSub && (
                        <span
                          className="field-hint categoria-error"
                          role="alert"
                        >
                          Revisa el campo «{acciones.errorNuevaSub.campo}»:{" "}
                          {acciones.errorNuevaSub.mensaje}
                        </span>
                      )}
                    </article>
                  )}
                </div>
              )}
            </div>
          ))}
        </div>
      )}
    </section>
  );
}

export function BloqueArchivadas({
  archivadas,
  ocupado,
  onVerDetalle,
  onDesarchivar,
}: {
  archivadas: CategoriaArchivada[];
  ocupado: boolean;
  onVerDetalle: (n: CategoriaNodo) => void;
  onDesarchivar: (n: CategoriaNodo) => void;
}) {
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
            <article
              key={n.id}
              className={`account-card account-card-archivada ${estilos["categoria-card"]}`}
            >
              <div className={estilos["categoria-archivada-fila"]}>
                <button
                  type="button"
                  className={estilos["categoria-card-trigger"]}
                  aria-label={`Ver movimientos históricos de ${n.nombre}`}
                  onClick={() => onVerDetalle(n)}
                >
                  <span className={estilos["categoria-card-text"]}>
                    <span className={estilos["categoria-nombre-fila"]}>
                      <span className={estilos["categoria-nombre"]}>
                        {n.nombre}
                      </span>
                      <span
                        className={`badge ${n.tipo === "gasto" ? "badge-gasto" : "badge-ingreso"}`}
                      >
                        {n.tipo === "gasto" ? "Gasto" : "Ingreso"}
                      </span>
                      <span className="badge">Archivada</span>
                    </span>
                    <span className="account-meta text-normal">
                      {padreNombre === null
                        ? "Categoría"
                        : `Subcategoría de ${padreNombre}`}
                    </span>
                  </span>
                </button>
                <button
                  type="button"
                  className={`btn btn-secondary btn-sm ${estilos["categoria-archivada-accion"]}`}
                  disabled={ocupado}
                  onClick={() => onDesarchivar(n)}
                >
                  Desarchivar
                </button>
              </div>
            </article>
          ))}
        </div>
      )}
    </section>
  );
}
