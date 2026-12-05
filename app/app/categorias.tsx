"use client";

import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";

import { agruparActivas, contarSubcategorias } from "@/lib/categorias";
import type {
  Categoria,
  CategoriaConHijas,
  CategoriaNodo,
  ErrorDominio,
  TipoCategoria,
} from "@/lib/tipos";
import { normalizarError } from "@/lib/utilidades";

// TEMPORAL: pon true para ver el diseño de dos niveles sin backend.
const MOSTRAR_EJEMPLO = false;

const EJEMPLO: CategoriaNodo[] = [
  { id: "g1", nombre: "Alimentación", tipo: "gasto", padreId: null, archivada: false, hermanaDuplicada: false },
  { id: "g1a", nombre: "Mercado", tipo: "gasto", padreId: "g1", archivada: false, hermanaDuplicada: false },
  { id: "g1b", nombre: "Restaurantes", tipo: "gasto", padreId: "g1", archivada: false, hermanaDuplicada: false },
  { id: "g2", nombre: "Transporte", tipo: "gasto", padreId: null, archivada: false, hermanaDuplicada: false },
  { id: "g3", nombre: "Otros gastos", tipo: "gasto", padreId: null, archivada: false, hermanaDuplicada: false },
  { id: "i1", nombre: "Salario", tipo: "ingreso", padreId: null, archivada: false, hermanaDuplicada: false },
  { id: "i1a", nombre: "Bono", tipo: "ingreso", padreId: "i1", archivada: false, hermanaDuplicada: false },
];

// TEMPORAL: mientras no exista "listar_categorias_gestion", se usa la lista plana actual.
function desdeCategoriasPlanas(lista: Categoria[]): CategoriaNodo[] {
  return lista.map((c) => ({
    id: `${c.tipo}:${c.nombre}`,
    nombre: c.nombre,
    tipo: c.tipo,
    padreId: null,
    archivada: false,
    hermanaDuplicada: false,
  }));
}

async function leerCategorias(): Promise<CategoriaNodo[]> {
  if (MOSTRAR_EJEMPLO) return EJEMPLO;
  try {
    return await invoke<CategoriaNodo[]>("listar_categorias_gestion");
  } catch {
    return desdeCategoriasPlanas(await invoke<Categoria[]>("listar_categorias"));
  }
}

function BloqueTipo({
  tipo,
  grupos,
}: {
  tipo: TipoCategoria;
  grupos: CategoriaConHijas[];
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
              <article className="account-card">
                <div className="account-card-leading">
                  <span
                    className={`movement-icon ${esGasto ? "movement-icon-negative" : "movement-icon-positive"}`}
                    aria-hidden="true"
                  >
                    {esGasto ? "↓" : "↑"}
                  </span>
                  <div className="account-card-info">
                    <div className="account-name-row">
                      <span className="account-name">{categoria.nombre}</span>
                      <span className={`badge ${esGasto ? "badge-gasto" : "badge-ingreso"}`}>
                        {esGasto ? "Gasto" : "Ingreso"}
                      </span>
                    </div>
                    <span className="account-meta text-normal">
                      Categoría ·{" "}
                      {subcategorias.length === 0
                        ? "sin subcategorías"
                        : `${subcategorias.length} ${subcategorias.length === 1 ? "subcategoría" : "subcategorías"}`}
                    </span>
                  </div>
                </div>
              </article>

              {subcategorias.length > 0 && (
                <div className="subcategoria-lista">
                  {subcategorias.map((sub) => (
                    <article key={sub.id} className="account-card account-card-sub">
                      <div className="account-card-leading">
                        <span className="subcategoria-marca" aria-hidden="true">
                          ↳
                        </span>
                        <div className="account-card-info">
                          <span className="account-name">{sub.nombre}</span>
                          <span className="account-meta text-normal">
                            Subcategoría de {categoria.nombre}
                          </span>
                        </div>
                      </div>
                    </article>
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

export default function PantallaCategorias() {
  const [nodos, setNodos] = useState<CategoriaNodo[]>([]);
  const [cargando, setCargando] = useState(true);
  const [error, setError] = useState<ErrorDominio | null>(null);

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

  const gastos = agruparActivas(nodos, "gasto");
  const ingresos = agruparActivas(nodos, "ingreso");
  const totalCategorias = gastos.length + ingresos.length;
  const totalSub = contarSubcategorias(gastos) + contarSubcategorias(ingresos);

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
        </div>
      </section>

      {error && (
        <div className="error-alert" role="alert">
          {error.mensaje}
        </div>
      )}

      {!cargando && !error && (
        <div className="categorias-columnas">
          <BloqueTipo tipo="gasto" grupos={gastos} />
          <BloqueTipo tipo="ingreso" grupos={ingresos} />
        </div>
      )}
    </main>
  );
}