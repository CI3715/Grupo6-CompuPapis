"use client";

import EstadoCarga from "@/components/ui/EstadoCarga";
import { formatearMesLegible } from "@/lib/presupuestos";
import type { AvancePresupuestoMensual, CategoriaNodo } from "@/lib/tipos";

import TarjetaPresupuesto from "./TarjetaPresupuesto";

interface ListaPresupuestosProps {
  mes: string;
  avances: AvancePresupuestoMensual[];
  categorias: CategoriaNodo[];
  hayCategoriasGasto: boolean;
  cargando: boolean;
  guardando: boolean;
  confirmandoQuitarId: string | null;
  obtenerSimbolo: (codigo: string) => string;
  onIrCategorias: () => void;
  onIrTasas: () => void;
  onAbrirDefinir: () => void;
  onAbrirCambiar: (item: AvancePresupuestoMensual) => void;
  onToggleConfirmarQuitar: (categoriaId: string) => void;
  onCancelarQuitar: () => void;
  onConfirmarQuitar: (categoriaId: string, categoriaNombre: string) => void;
}

export default function ListaPresupuestos({
  mes,
  avances,
  categorias,
  hayCategoriasGasto,
  cargando,
  guardando,
  confirmandoQuitarId,
  obtenerSimbolo,
  onIrCategorias,
  onIrTasas,
  onAbrirDefinir,
  onAbrirCambiar,
  onToggleConfirmarQuitar,
  onCancelarQuitar,
  onConfirmarQuitar,
}: ListaPresupuestosProps) {
  return (
    <section className="section-block" aria-label="Listado de presupuestos">
      <div className="section-header-inline">
        <h2 className="section-title">
          Presupuestos de {mes ? formatearMesLegible(mes) : "este mes"} (
          {avances.length})
        </h2>
        {!hayCategoriasGasto && (
          <button
            type="button"
            className="btn btn-secondary btn-sm"
            onClick={onIrCategorias}
          >
            Gestionar categorías
          </button>
        )}
      </div>

      {cargando ? (
        <EstadoCarga mensaje="Calculando avance de presupuestos…" />
      ) : avances.length === 0 ? (
        <div className="empty-state">
          <p className="empty-title">
            No hay presupuestos activos para{" "}
            {mes ? formatearMesLegible(mes) : "este mes"}
          </p>
          <p className="empty-description">
            Define un límite mensual para cualquier categoría o subcategoría de
            gasto y controla tu avance con avisos automáticos.
          </p>
          <button
            type="button"
            className="btn btn-primary"
            onClick={onAbrirDefinir}
            disabled={!hayCategoriasGasto}
          >
            + Definir mi primer presupuesto
          </button>
        </div>
      ) : (
        <div className="flex flex-col gap-3.5">
          {avances.map((item) => (
            <TarjetaPresupuesto
              key={item.presupuesto.categoriaId}
              item={item}
              categorias={categorias}
              obtenerSimbolo={obtenerSimbolo}
              guardando={guardando}
              confirmandoQuitar={
                confirmandoQuitarId === item.presupuesto.categoriaId
              }
              onCambiar={onAbrirCambiar}
              onToggleConfirmarQuitar={onToggleConfirmarQuitar}
              onCancelarQuitar={onCancelarQuitar}
              onConfirmarQuitar={onConfirmarQuitar}
              onIrTasas={onIrTasas}
            />
          ))}
        </div>
      )}
    </section>
  );
}
