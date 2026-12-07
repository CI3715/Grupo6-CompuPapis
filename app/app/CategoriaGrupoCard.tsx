"use client";

import type { Categoria } from "@/lib/tipos";
import {
  CATEGORIA_DEFECTO_GRUPO,
  combinarCategoriasConPrueba,
  listarCategoriasGastoActivas,
  resolverCategoriaGrupo,
} from "@/lib/sugerencias";

interface CategoriaGrupoCardProps {
  grupoId: string;
  categoriaElegida: string | null;
  categorias: Categoria[];
  ocupado: boolean;
  onCambiarCategoria: (categoria: string | null) => void;
}

export default function CategoriaGrupoCard({
  grupoId,
  categoriaElegida,
  categorias,
  ocupado,
  onCambiarCategoria,
}: CategoriaGrupoCardProps) {
  const categoriasDisponibles = combinarCategoriasConPrueba(categorias);
  const opcionesGasto = listarCategoriasGastoActivas(
    categoriasDisponibles,
  ).filter((c) => c.valor !== CATEGORIA_DEFECTO_GRUPO);
  const estado = resolverCategoriaGrupo(
    grupoId,
    categoriaElegida,
    categoriasDisponibles,
  );

  return (
    <section className="form-card" aria-label="Categoría para partes del grupo">
      <h2 className="form-title">Categoría para mis partes</h2>
      <p className="social-muted">
        Elige la categoría o subcategoría en la que se clasificarán las partes
        que recibas de este grupo en adelante. Las partes ya aplicadas no
        cambian.
      </p>

      <div className="group-category-status" role="status">
        <span>Categoría actual:</span>
        <strong>{estado.categoriaMostrada}</strong>
        {estado.esPorDefecto && <span className="badge">Por defecto</span>}
      </div>

      <label className="form-label" htmlFor="categoria-grupo">
        Categoría para partes futuras
      </label>
      <select
        id="categoria-grupo"
        className="form-control"
        value={estado.categoriaElegida ?? ""}
        disabled={ocupado}
        onChange={(e) => {
          const valor = e.target.value;
          onCambiarCategoria(valor ? valor : null);
        }}
      >
        <option value="">{CATEGORIA_DEFECTO_GRUPO} (por defecto)</option>
        {opcionesGasto.map((cat) => (
          <option key={cat.valor} value={cat.valor}>
            {cat.etiqueta}
          </option>
        ))}
      </select>
    </section>
  );
}
