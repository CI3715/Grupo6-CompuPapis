"use client";

import { invoke } from "@tauri-apps/api/core";
import { useRef, useState } from "react";

import CampoMonto from "@/components/ui/CampoMonto";
import SelectorFecha from "@/components/ui/SelectorFecha";
import { leerNodosCategorias } from "@/app/AppProvider";
import SugerenciaCategoriaBanner from "@/components/ui/SugerenciaCategoriaBanner";
import {
  buscarCategoriaActiva,
  opcionesActivas,
  primeraCategoriaId,
  rutaCategoriaActiva,
} from "@/lib/opcionesCategoria";
import {
  consultarSugerenciaCategoria,
  leerHistorialAprendidoLocal,
  registrarAprendizajeLocal,
} from "@/lib/servicio-entrega9";
import {
  aceptarSugerenciaActual,
  aplicarSugerenciaEnFormulario,
  seleccionarCategoriaManual,
} from "@/lib/sugerencias";
import type {
  Categoria,
  CategoriaNodo,
  Cuenta,
  DetalleCuenta,
  ErrorDominio,
  MovimientoHistorialSugerencia,
  ResultadoRegistroMovimiento,
  SugerenciaCategoria,
} from "@/lib/tipos";
import { normalizarError } from "@/lib/utilidades";

interface EvaluacionMovimiento {
  dejaSaldoNegativo: boolean;
  saldoResultante: string;
}

interface FormularioMovimientoProps {
  cuenta: Cuenta;
  decimales: number;
  detalleCuenta: DetalleCuenta;
  tipoInicial: "gasto" | "ingreso";
  fechaInicial: string;
  categorias: CategoriaNodo[];
  onActualizarCategorias: (nodos: CategoriaNodo[]) => void;
  onGuardado: (resultado: ResultadoRegistroMovimiento) => Promise<void>;
  onCancelar: () => void;
}

export default function FormularioMovimiento({
  cuenta,
  decimales,
  detalleCuenta,
  tipoInicial,
  fechaInicial,
  categorias,
  onActualizarCategorias,
  onGuardado,
  onCancelar,
}: FormularioMovimientoProps) {
  const [tipoMovimiento, setTipoMovimiento] = useState<"gasto" | "ingreso">(
    tipoInicial,
  );
  const [montoMovimiento, setMontoMovimiento] = useState("");
  const [fechaMovimiento, setFechaMovimiento] = useState(fechaInicial);
  // En gastos se deja vacío para no adivinar "Otros gastos" cuando no hay sugerencia (RF-INF-06)
  const [categoriaMovimiento, setCategoriaMovimiento] = useState(
    tipoInicial === "gasto" ? "" : primeraCategoriaId(categorias, tipoInicial),
  );
  const [seleccionManualCategoria, setSeleccionManualCategoria] =
    useState(false);
  const [sugerenciaCategoria, setSugerenciaCategoria] =
    useState<SugerenciaCategoria | null>(null);
  const [mostrandoComoSugerida, setMostrandoComoSugerida] = useState(false);
  const [sugerenciaAceptada, setSugerenciaAceptada] = useState(false);
  const [notaMovimiento, setNotaMovimiento] = useState("");
  const [errorMovimiento, setErrorMovimiento] = useState<ErrorDominio | null>(
    null,
  );
  const [advertenciaSaldoNegativo, setAdvertenciaSaldoNegativo] =
    useState(false);
  const [mostrarNuevaCategoria, setMostrarNuevaCategoria] = useState(false);
  const [nombreNuevaCategoria, setNombreNuevaCategoria] = useState("");
  const [guardando, setGuardando] = useState(false);

  const selectCategoriaRef = useRef<HTMLSelectElement | null>(null);
  const solicitudSugerencia = useRef(0);
  const operacionEnCurso = useRef(false);

  const gruposCategoria = opcionesActivas(categorias, tipoMovimiento);
  const rutaCategoria = rutaCategoriaActiva(categorias, categoriaMovimiento);

  const actualizarSugerenciaParaNota = async (
    textoNota: string,
    tipoActual: "gasto" | "ingreso",
    esSeleccionManual: boolean,
    categoriaActual: string,
  ) => {
    const idSolicitud = ++solicitudSugerencia.current;
    if (tipoActual !== "gasto" || !textoNota.trim()) {
      const siguiente = aplicarSugerenciaEnFormulario(
        {
          categoriaSeleccionada: categoriaActual,
          seleccionManual: esSeleccionManual,
          sugerencia: null,
          mostrandoComoSugerida: false,
        },
        null,
      );
      setCategoriaMovimiento(siguiente.categoriaSeleccionada);
      setSugerenciaCategoria(null);
      setMostrandoComoSugerida(false);
      setSugerenciaAceptada(false);
      return;
    }

    const historialAprendido = leerHistorialAprendidoLocal();
    const historialCuenta: MovimientoHistorialSugerencia[] = (
      detalleCuenta.movimientos ?? []
    )
      .filter(
        (m) => m.tipo === "gasto" && !m.esAjuste && !m.esGastoDeGrupo && m.nota,
      )
      .map((m, idx) => ({
        nota: m.nota ?? "",
        categoriaValor: m.categoria,
        categoriaEtiqueta: m.categoria,
        fecha: m.fecha,
        orden: idx + 1,
      }));
    const historialTotal = [...historialCuenta, ...historialAprendido];

    let propuesta: SugerenciaCategoria | null;
    try {
      propuesta = await consultarSugerenciaCategoria(
        textoNota,
        historialTotal,
        categorias,
      );
    } catch (err: unknown) {
      if (idSolicitud === solicitudSugerencia.current) {
        setErrorMovimiento(normalizarError(err));
      }
      return;
    }
    if (idSolicitud !== solicitudSugerencia.current) return;

    const siguiente = aplicarSugerenciaEnFormulario(
      {
        categoriaSeleccionada: categoriaActual,
        seleccionManual: esSeleccionManual,
        sugerencia: sugerenciaCategoria,
        mostrandoComoSugerida,
      },
      propuesta,
    );
    setCategoriaMovimiento(siguiente.categoriaSeleccionada);
    setSugerenciaCategoria(siguiente.sugerencia);
    setMostrandoComoSugerida(siguiente.mostrandoComoSugerida);
    if (
      siguiente.sugerencia?.categoriaValor !==
      sugerenciaCategoria?.categoriaValor
    ) {
      setSugerenciaAceptada(false);
    }
  };

  const manejarCrearCategoria = async () => {
    setErrorMovimiento(null);
    try {
      const nueva = await invoke<Categoria>("crear_categoria", {
        nombre: nombreNuevaCategoria,
        tipo: tipoMovimiento,
      });
      const nodos = await leerNodosCategorias();
      onActualizarCategorias(nodos);
      setCategoriaMovimiento(
        buscarCategoriaActiva(nodos, tipoMovimiento, nueva.nombre) ?? "",
      );
      setNombreNuevaCategoria("");
      setMostrarNuevaCategoria(false);
    } catch (err: unknown) {
      setErrorMovimiento(normalizarError(err));
    }
  };

  const manejarRegistrarMovimiento = async (
    confirmadoSaldoNegativo = false,
  ) => {
    if (operacionEnCurso.current) return;
    setErrorMovimiento(null);

    operacionEnCurso.current = true;
    setGuardando(true);
    try {
      const evaluacion = await invoke<EvaluacionMovimiento>(
        "evaluar_movimiento",
        {
          cuentaId: cuenta.id,
          tipo: tipoMovimiento,
          monto: montoMovimiento,
        },
      );
      if (evaluacion.dejaSaldoNegativo && !confirmadoSaldoNegativo) {
        setAdvertenciaSaldoNegativo(true);
        return;
      }
      const resultadoRegistro = await invoke<ResultadoRegistroMovimiento>(
        "registrar_movimiento",
        {
          cuentaId: cuenta.id,
          tipo: tipoMovimiento,
          monto: montoMovimiento,
          fecha: fechaMovimiento,
          categoria: categoriaMovimiento,
          nota: notaMovimiento || null,
        },
      );
      if (
        tipoMovimiento === "gasto" &&
        notaMovimiento.trim() &&
        categoriaMovimiento.trim()
      ) {
        registrarAprendizajeLocal(
          notaMovimiento,
          categoriaMovimiento,
          fechaMovimiento,
        );
      }
      await onGuardado(resultadoRegistro);
    } catch (err: unknown) {
      setErrorMovimiento(normalizarError(err));
    } finally {
      operacionEnCurso.current = false;
      setGuardando(false);
    }
  };

  return (
    <section className="form-card" aria-label="Registrar movimiento">
      <h3 className="form-title">
        Registrar {tipoMovimiento === "gasto" ? "gasto" : "ingreso"} en{" "}
        {cuenta.moneda}
      </h3>
      <p className="form-subtitle">
        La moneda del movimiento es siempre la de la cuenta ({cuenta.moneda}).
      </p>

      {errorMovimiento && (
        <div className="error-alert" role="alert">
          <div className="error-alert-body">
            <strong aria-hidden="true">!</strong>
            <div>
              <strong>Revisa el campo «{errorMovimiento.campo}»: </strong>
              <span>{errorMovimiento.mensaje}</span>
            </div>
          </div>
        </div>
      )}

      {/* Advertencia de Saldo Negativo (RF-LIB-04) */}
      {advertenciaSaldoNegativo && (
        <div className="warning-alert" role="alert">
          <div>
            <strong>Advertencia de saldo negativo: </strong>
            <span>
              Este gasto dejará el saldo de la cuenta en negativo. ¿Deseas
              confirmarlo de todas formas?
            </span>
          </div>
          <div className="warning-alert-actions">
            <button
              type="button"
              className="btn btn-primary btn-sm"
              disabled={guardando}
              onClick={() => void manejarRegistrarMovimiento(true)}
            >
              Sí, confirmar gasto
            </button>
            <button
              type="button"
              className="btn btn-ghost btn-sm"
              onClick={() => setAdvertenciaSaldoNegativo(false)}
            >
              Cancelar
            </button>
          </div>
        </div>
      )}

      <form
        onSubmit={(e) => {
          e.preventDefault();
          void manejarRegistrarMovimiento();
        }}
      >
        <div className="form-row">
          <div>
            <label className="form-label" htmlFor="mov-tipo">
              Tipo
            </label>
            <select
              id="mov-tipo"
              value={tipoMovimiento}
              onChange={(e) => {
                const nuevoTipo = e.target.value as "gasto" | "ingreso";
                setTipoMovimiento(nuevoTipo);
                const inicial =
                  nuevoTipo === "gasto"
                    ? ""
                    : primeraCategoriaId(categorias, nuevoTipo);
                setCategoriaMovimiento(inicial);
                setSeleccionManualCategoria(false);
                setSugerenciaCategoria(null);
                setMostrandoComoSugerida(false);
                setSugerenciaAceptada(false);
                setAdvertenciaSaldoNegativo(false);
                if (nuevoTipo === "gasto" && notaMovimiento.trim()) {
                  void actualizarSugerenciaParaNota(
                    notaMovimiento,
                    nuevoTipo,
                    false,
                    "",
                  );
                }
              }}
              className="form-control"
            >
              <option value="gasto">Gasto</option>
              <option value="ingreso">Ingreso</option>
            </select>
          </div>

          <div>
            <label className="form-label" htmlFor="mov-monto">
              Monto ({cuenta.moneda})
            </label>
            <CampoMonto
              id="mov-monto"
              decimales={decimales}
              value={montoMovimiento}
              onValueChange={(valor) => {
                setMontoMovimiento(valor);
                setAdvertenciaSaldoNegativo(false);
              }}
              className={`form-control ${errorMovimiento?.campo === "monto" ? "input-error" : ""}`}
            />
          </div>

          <div>
            <label className="form-label" htmlFor="mov-fecha">
              Fecha
            </label>
            <SelectorFecha
              id="mov-fecha"
              value={fechaMovimiento}
              required
              onChange={setFechaMovimiento}
              className={
                errorMovimiento?.campo === "fecha" ? "input-error" : ""
              }
            />
          </div>
        </div>

        <div className="form-row">
          <div>
            <label className="form-label" htmlFor="mov-nota">
              {tipoMovimiento === "gasto"
                ? "Nombre de la compra / Nota"
                : "Nota (opcional)"}
            </label>
            <input
              id="mov-nota"
              type="text"
              value={notaMovimiento}
              onChange={(e) => {
                const texto = e.target.value;
                setNotaMovimiento(texto);
                void actualizarSugerenciaParaNota(
                  texto,
                  tipoMovimiento,
                  seleccionManualCategoria,
                  categoriaMovimiento,
                );
              }}
              placeholder={
                tipoMovimiento === "gasto"
                  ? "Ej: Mercado del sábado, Gasolina, Farmacia"
                  : "Ej: Pago de quincena"
              }
              className="form-control"
            />
            {tipoMovimiento === "gasto" && (
              <span className="field-hint">
                La sugerencia se calcula localmente según tu historial y
                palabras clave habituales, sin enviar datos al servidor.
              </span>
            )}
          </div>

          <div>
            <div className="form-label-row">
              <span className="label-with-badge">
                <label className="form-label" htmlFor="mov-categoria">
                  Categoría
                </label>
                {tipoMovimiento === "gasto" && mostrandoComoSugerida && (
                  <span className="badge badge-sugerida">Sugerida</span>
                )}
              </span>
              <button
                type="button"
                className="btn-link"
                onClick={() => setMostrarNuevaCategoria((prev) => !prev)}
              >
                {mostrarNuevaCategoria ? "Cerrar" : "+ Nueva categoría"}
              </button>
            </div>
            <select
              ref={selectCategoriaRef}
              id="mov-categoria"
              value={categoriaMovimiento}
              onChange={(e) => {
                const valor = e.target.value;
                const siguiente = seleccionarCategoriaManual(
                  {
                    categoriaSeleccionada: categoriaMovimiento,
                    seleccionManual: seleccionManualCategoria,
                    sugerencia: sugerenciaCategoria,
                    mostrandoComoSugerida,
                  },
                  valor,
                );
                setCategoriaMovimiento(siguiente.categoriaSeleccionada);
                setSeleccionManualCategoria(siguiente.seleccionManual);
                setMostrandoComoSugerida(siguiente.mostrandoComoSugerida);
                if (valor !== sugerenciaCategoria?.categoriaValor) {
                  setSugerenciaAceptada(false);
                }
              }}
              className={`form-control ${errorMovimiento?.campo === "categoria" ? "input-error" : ""}`}
            >
              <option value="">Seleccione categoría...</option>
              {gruposCategoria.map(({ categoria, subcategorias }) =>
                subcategorias.length === 0 ? (
                  <option key={categoria.id} value={categoria.id}>
                    {categoria.nombre}
                  </option>
                ) : (
                  <optgroup key={categoria.id} label={categoria.nombre}>
                    <option value={categoria.id}>
                      {categoria.nombre} (general)
                    </option>
                    {subcategorias.map((sub) => (
                      <option key={sub.id} value={sub.id}>
                        {sub.nombre}
                      </option>
                    ))}
                  </optgroup>
                ),
              )}
            </select>

            {rutaCategoria && (
              <span className="field-hint">
                Categoría elegida: {rutaCategoria}
              </span>
            )}

            {mostrarNuevaCategoria && (
              <div className="inline-input-row">
                <input
                  type="text"
                  aria-label="Nombre de nueva categoría"
                  value={nombreNuevaCategoria}
                  onChange={(e) => setNombreNuevaCategoria(e.target.value)}
                  placeholder="Nombre de nueva categoría"
                  className="form-control"
                />
                <button
                  type="button"
                  onClick={() => void manejarCrearCategoria()}
                  className="btn btn-secondary btn-sm"
                >
                  Añadir
                </button>
              </div>
            )}
          </div>
        </div>

        {tipoMovimiento === "gasto" && (
          <SugerenciaCategoriaBanner
            sugerencia={sugerenciaCategoria}
            aceptada={sugerenciaAceptada}
            onAceptar={() => {
              const siguiente = aceptarSugerenciaActual({
                categoriaSeleccionada: categoriaMovimiento,
                seleccionManual: seleccionManualCategoria,
                sugerencia: sugerenciaCategoria,
                mostrandoComoSugerida,
              });
              setCategoriaMovimiento(siguiente.categoriaSeleccionada);
              setSeleccionManualCategoria(siguiente.seleccionManual);
              setMostrandoComoSugerida(siguiente.mostrandoComoSugerida);
              setSugerenciaAceptada(true);
            }}
          />
        )}

        <div className="form-actions form-actions-spaced">
          <button
            type="button"
            onClick={onCancelar}
            className="btn btn-ghost"
            disabled={guardando}
          >
            Cancelar
          </button>
          <button
            type="submit"
            className="btn btn-primary"
            disabled={guardando}
          >
            {guardando ? "Guardando…" : "Guardar movimiento"}
          </button>
        </div>
      </form>
    </section>
  );
}
