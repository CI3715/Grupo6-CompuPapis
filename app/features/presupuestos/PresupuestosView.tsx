"use client";

import AlertaError from "@/components/ui/AlertaError";
import { formatearMesLegible } from "@/lib/presupuestos";

import FormularioPresupuesto from "./FormularioPresupuesto";
import ListaPresupuestos from "./ListaPresupuestos";
import SelectorMesPresupuestos from "./SelectorMesPresupuestos";
import { usePresupuestos } from "./usePresupuestos";

interface PresupuestosViewProps {
  onIrTasas: () => void;
  onIrInforme: () => void;
  onIrCategorias: () => void;
}

export default function PresupuestosView({
  onIrTasas,
  onIrInforme,
  onIrCategorias,
}: PresupuestosViewProps) {
  const {
    mesActual,
    mes,
    setMes,
    monedaBase,
    decimalesBase,
    simboloBase,
    obtenerSimbolo,
    categorias,
    gruposGasto,
    avances,
    cargando,
    resumenEstados,
    errorGeneral,
    mensajeExito,
    modoForm,
    categoriaIdForm,
    setCategoriaIdForm,
    montoForm,
    setMontoForm,
    umbralForm,
    setUmbralForm,
    errorForm,
    guardando,
    confirmandoQuitarId,
    setConfirmandoQuitarId,
    recargar,
    abrirDefinir,
    abrirCambiar,
    cerrarFormulario,
    manejarGuardarPresupuesto,
    manejarQuitarPresupuesto,
  } = usePresupuestos();

  return (
    <main className="page-view">
      <section className="hero-card" aria-label="Resumen de presupuestos">
        <div className="hero-top">
          <div>
            <span className="hero-eyebrow">Control mensual</span>
            <h1 className="hero-title">Presupuestos</h1>
            <p className="hero-subtitle">
              Fija límites mensuales por categoría o subcategoría de gasto en tu
              moneda base ({monedaBase}).
            </p>
          </div>

          <div className="hero-actions">
            <button
              type="button"
              className="btn btn-hero-ghost"
              onClick={onIrInforme}
            >
              Gasto por categoría
            </button>
            <button
              type="button"
              className="btn btn-hero-light"
              onClick={abrirDefinir}
              disabled={gruposGasto.length === 0}
            >
              + Nuevo presupuesto
            </button>
          </div>
        </div>

        <div className="hero-pills">
          <div className="hero-chip">
            <span className="hero-chip-label">Activos</span>
            <strong className="hero-chip-value">{resumenEstados.total}</strong>
          </div>
          <div className="hero-chip">
            <span className="hero-chip-label">En orden</span>
            <strong className="hero-chip-value">
              {resumenEstados.enOrden}
            </strong>
          </div>
          <div className="hero-chip">
            <span className="hero-chip-label">Cerca del límite</span>
            <strong className="hero-chip-value">
              {resumenEstados.cercaDelLimite}
            </strong>
          </div>
          <div className="hero-chip">
            <span className="hero-chip-label">Excedidos</span>
            <strong className="hero-chip-value">
              {resumenEstados.excedidos}
            </strong>
          </div>
          {resumenEstados.pendientesTasa > 0 && (
            <div className="hero-chip">
              <span className="hero-chip-label">Falta tasa</span>
              <strong className="hero-chip-value">
                {resumenEstados.pendientesTasa}
              </strong>
            </div>
          )}
        </div>
      </section>

      <SelectorMesPresupuestos
        mes={mes}
        mesActual={mesActual}
        monedaBase={monedaBase}
        cargando={cargando}
        onCambiarMes={setMes}
      />

      {mesActual && mes && mes !== mesActual && (
        <div className="info-alert" role="status">
          Estás consultando <strong>{formatearMesLegible(mes)}</strong>. Los
          presupuestos que definas, cambies o quites aplican desde el mes en
          curso ({formatearMesLegible(mesActual)}) sin modificar meses
          anteriores.
        </div>
      )}

      {errorGeneral && (
        <AlertaError error={errorGeneral} onReintentar={recargar} />
      )}

      {mensajeExito && (
        <div className="success-alert" role="status">
          {mensajeExito}
        </div>
      )}

      {modoForm !== "cerrado" && (
        <FormularioPresupuesto
          modo={modoForm}
          gruposGasto={gruposGasto}
          monedaBase={monedaBase}
          decimales={decimalesBase}
          simboloBase={simboloBase}
          categoriaId={categoriaIdForm}
          monto={montoForm}
          umbral={umbralForm}
          error={errorForm}
          guardando={guardando}
          onCambiarCategoria={setCategoriaIdForm}
          onCambiarMonto={setMontoForm}
          onCambiarUmbral={setUmbralForm}
          onCancelar={cerrarFormulario}
          onSubmit={(e) => void manejarGuardarPresupuesto(e)}
        />
      )}

      <ListaPresupuestos
        mes={mes}
        avances={avances}
        categorias={categorias}
        hayCategoriasGasto={gruposGasto.length > 0}
        cargando={cargando}
        guardando={guardando}
        confirmandoQuitarId={confirmandoQuitarId}
        obtenerSimbolo={obtenerSimbolo}
        onIrCategorias={onIrCategorias}
        onIrTasas={onIrTasas}
        onAbrirDefinir={abrirDefinir}
        onAbrirCambiar={abrirCambiar}
        onToggleConfirmarQuitar={(id) =>
          setConfirmandoQuitarId((actual) => (actual === id ? null : id))
        }
        onCancelarQuitar={() => setConfirmandoQuitarId(null)}
        onConfirmarQuitar={(categoriaId, nombre) =>
          void manejarQuitarPresupuesto(categoriaId, nombre)
        }
      />
    </main>
  );
}
