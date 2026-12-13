"use client";

import { useEffect, useRef, useState } from "react";

import { formatearFecha, obtenerFechaLocalInicial } from "@/lib/utilidades";

import styles from "./SelectorFecha.module.css";

interface SelectorFechaProps {
  id?: string;
  name?: string;
  value?: string;
  defaultValue?: string;
  max?: string;
  min?: string;
  required?: boolean;
  disabled?: boolean;
  placeholder?: string;
  className?: string;
  "aria-label"?: string;
  onChange?: (nuevaFecha: string) => void;
}

const MESES_CORTOS = [
  "Ene",
  "Feb",
  "Mar",
  "Abr",
  "May",
  "Jun",
  "Jul",
  "Ago",
  "Sep",
  "Oct",
  "Nov",
  "Dic",
];

const MESES_LARGOS = [
  "Enero",
  "Febrero",
  "Marzo",
  "Abril",
  "Mayo",
  "Junio",
  "Julio",
  "Agosto",
  "Septiembre",
  "Octubre",
  "Noviembre",
  "Diciembre",
];

const DIAS_SEMANA = ["Lu", "Ma", "Mi", "Ju", "Vi", "Sá", "Do"];

function parsearIso(
  iso: string,
): { anio: number; mes: number; dia: number } | null {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(iso.trim());
  if (!m) return null;
  const anio = Number(m[1]);
  const mes = Number(m[2]);
  const dia = Number(m[3]);
  if (mes < 1 || mes > 12 || dia < 1 || dia > 31) return null;
  return { anio, mes, dia };
}

function construirIso(anio: number, mes: number, dia: number): string {
  return `${String(anio).padStart(4, "0")}-${String(mes).padStart(2, "0")}-${String(dia).padStart(2, "0")}`;
}

function diasEnMes(anio: number, mes: number): number {
  return new Date(Date.UTC(anio, mes, 0)).getUTCDate();
}

/** 0 = Lunes ... 6 = Domingo */
function primerDiaSemanaLunes(anio: number, mes: number): number {
  const dow = new Date(Date.UTC(anio, mes - 1, 1)).getUTCDay();
  return (dow + 6) % 7;
}

export default function SelectorFecha({
  id,
  name,
  value,
  defaultValue = "",
  max,
  min,
  required = false,
  disabled = false,
  placeholder = "Seleccionar fecha",
  className = "",
  "aria-label": ariaLabel,
  onChange,
}: SelectorFechaProps) {
  const esControlado = value !== undefined;
  const [valorInterno, setValorInterno] = useState(defaultValue);
  const valorActual = esControlado ? value : valorInterno;

  const [hoyLocal] = useState(obtenerFechaLocalInicial);
  const baseInicial = parsearIso(valorActual) ??
    parsearIso(max || hoyLocal) ?? {
      anio: new Date().getUTCFullYear(),
      mes: new Date().getUTCMonth() + 1,
      dia: new Date().getUTCDate(),
    };

  const [abierto, setAbierto] = useState(false);
  const [modo, setModo] = useState<"dias" | "meses">("dias");
  const [anioVista, setAnioVista] = useState(baseInicial.anio);
  const [mesVista, setMesVista] = useState(baseInicial.mes);
  const contenedorRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!abierto) return;
    const manejarClickAfuera = (evento: MouseEvent) => {
      if (
        contenedorRef.current &&
        !contenedorRef.current.contains(evento.target as Node)
      ) {
        setAbierto(false);
      }
    };
    const manejarTecla = (evento: KeyboardEvent) => {
      if (evento.key === "Escape") {
        setAbierto(false);
      }
    };
    document.addEventListener("mousedown", manejarClickAfuera);
    document.addEventListener("keydown", manejarTecla);
    return () => {
      document.removeEventListener("mousedown", manejarClickAfuera);
      document.removeEventListener("keydown", manejarTecla);
    };
  }, [abierto]);

  const emitirCambio = (nuevaFecha: string) => {
    if (!esControlado) {
      setValorInterno(nuevaFecha);
    }
    onChange?.(nuevaFecha);
  };

  const abrirOCerrar = () => {
    if (disabled) return;
    setAbierto((prev) => {
      if (!prev) {
        const ref = parsearIso(valorActual) ?? parsearIso(max || hoyLocal);
        if (ref) {
          setAnioVista(ref.anio);
          setMesVista(ref.mes);
        }
        setModo("dias");
      }
      return !prev;
    });
  };

  const fechaDeshabilitada = (iso: string): boolean => {
    if (max && iso > max) return true;
    if (min && iso < min) return true;
    return false;
  };

  const mesDeshabilitado = (anio: number, mesNum: number): boolean => {
    const primerDia = construirIso(anio, mesNum, 1);
    const ultimoDia = construirIso(anio, mesNum, diasEnMes(anio, mesNum));
    if (max && primerDia > max) return true;
    if (min && ultimoDia < min) return true;
    return false;
  };

  const moverMes = (delta: number) => {
    const total = anioVista * 12 + (mesVista - 1) + delta;
    const nuevoAnio = Math.floor(total / 12);
    const nuevoMes = (((total % 12) + 12) % 12) + 1;
    setAnioVista(nuevoAnio);
    setMesVista(nuevoMes);
  };

  const siguienteMesDeshabilitado = (() => {
    const total = anioVista * 12 + (mesVista - 1) + 1;
    return mesDeshabilitado(
      Math.floor(total / 12),
      (((total % 12) + 12) % 12) + 1,
    );
  })();

  const anteriorMesDeshabilitado = (() => {
    const total = anioVista * 12 + (mesVista - 1) - 1;
    return mesDeshabilitado(
      Math.floor(total / 12),
      (((total % 12) + 12) % 12) + 1,
    );
  })();

  const totalDias = diasEnMes(anioVista, mesVista);
  const desplazamiento = primerDiaSemanaLunes(anioVista, mesVista);
  const celdasVacias = Array.from({ length: desplazamiento }, (_, i) => i);
  const dias = Array.from({ length: totalDias }, (_, i) => i + 1);

  const anioReferencia = parsearIso(max || hoyLocal)?.anio ?? anioVista;
  const anioMax = max
    ? Number(max.slice(0, 4))
    : Math.max(anioReferencia + 5, anioVista + 2);
  const anioMin = min
    ? Number(min.slice(0, 4))
    : Math.min(anioReferencia - 10, anioVista - 2);
  const aniosDisponibles: number[] = [];
  for (
    let a = Math.max(anioMax, anioVista);
    a >= Math.min(anioMin, anioVista);
    a -= 1
  ) {
    aniosDisponibles.push(a);
  }

  const hoyPermitido = !fechaDeshabilitada(hoyLocal);

  return (
    <div className={styles.wrap} ref={contenedorRef}>
      {name && <input type="hidden" name={name} value={valorActual} />}

      <button
        id={id}
        type="button"
        value={valorActual}
        disabled={disabled}
        aria-label={ariaLabel}
        aria-haspopup="dialog"
        aria-expanded={abierto}
        onClick={abrirOCerrar}
        className={`form-control ${styles.trigger} ${!valorActual ? styles.triggerEmpty : ""} ${className}`.trim()}
      >
        <svg
          className={styles.calendarIcon}
          viewBox="0 0 20 20"
          fill="none"
          aria-hidden="true"
        >
          <rect
            x="3"
            y="4.5"
            width="14"
            height="12.5"
            rx="2.5"
            stroke="currentColor"
            strokeWidth="1.6"
          />
          <path
            d="M3 8.5H17M6.75 2.75V5.5M13.25 2.75V5.5"
            stroke="currentColor"
            strokeWidth="1.6"
            strokeLinecap="round"
          />
        </svg>
        <span className={styles.triggerText} suppressHydrationWarning>
          {valorActual ? formatearFecha(valorActual) : placeholder}
        </span>
        <span
          className={`${styles.chevron} ${abierto ? styles.chevronOpen : ""}`}
          aria-hidden="true"
        >
          ▾
        </span>
      </button>

      {abierto && (
        <div className={styles.popover} role="dialog" aria-label="Elegir fecha">
          {modo === "dias" ? (
            <>
              <div className={styles.popoverHeader}>
                <button
                  type="button"
                  className={styles.navArrow}
                  aria-label="Mes anterior"
                  disabled={anteriorMesDeshabilitado}
                  onClick={() => moverMes(-1)}
                >
                  ‹
                </button>

                <button
                  type="button"
                  className={styles.monthSwitchBtn}
                  aria-label="Elegir mes y año"
                  onClick={() => setModo("meses")}
                >
                  <span>
                    {MESES_LARGOS[mesVista - 1]} {anioVista}
                  </span>
                  <span className={styles.smallChevron} aria-hidden="true">
                    ▾
                  </span>
                </button>

                <button
                  type="button"
                  className={styles.navArrow}
                  aria-label="Mes siguiente"
                  disabled={siguienteMesDeshabilitado}
                  onClick={() => moverMes(1)}
                >
                  ›
                </button>
              </div>

              <div className={styles.weekdaysRow} aria-hidden="true">
                {DIAS_SEMANA.map((d) => (
                  <span key={d} className={styles.weekday}>
                    {d}
                  </span>
                ))}
              </div>

              <div
                className={styles.daysGrid}
                role="grid"
                aria-label="Días del mes"
              >
                {celdasVacias.map((idx) => (
                  <span key={`vacio-${idx}`} className={styles.emptyCell} />
                ))}
                {dias.map((dia) => {
                  const iso = construirIso(anioVista, mesVista, dia);
                  const seleccionado = iso === valorActual;
                  const esHoy = iso === hoyLocal;
                  const bloq = fechaDeshabilitada(iso);
                  return (
                    <button
                      key={iso}
                      type="button"
                      disabled={bloq}
                      aria-pressed={seleccionado}
                      aria-label={formatearFecha(iso)}
                      className={`${styles.dayCell} ${
                        seleccionado ? styles.dayCellSelected : ""
                      } ${esHoy && !seleccionado ? styles.dayCellToday : ""}`}
                      onClick={() => {
                        emitirCambio(iso);
                        setAbierto(false);
                      }}
                    >
                      {dia}
                    </button>
                  );
                })}
              </div>
            </>
          ) : (
            <>
              <div className={styles.popoverHeader}>
                <button
                  type="button"
                  className={styles.navArrow}
                  aria-label="Año anterior"
                  disabled={anioVista <= anioMin}
                  onClick={() => setAnioVista((a) => a - 1)}
                >
                  ‹
                </button>

                <select
                  aria-label="Año"
                  className={styles.yearSelect}
                  value={anioVista}
                  onChange={(e) => setAnioVista(Number(e.target.value))}
                >
                  {aniosDisponibles.map((anio) => (
                    <option key={anio} value={anio}>
                      {anio}
                    </option>
                  ))}
                </select>

                <button
                  type="button"
                  className={styles.navArrow}
                  aria-label="Año siguiente"
                  disabled={anioVista >= anioMax}
                  onClick={() => setAnioVista((a) => a + 1)}
                >
                  ›
                </button>
              </div>

              <div className={styles.monthsGrid} role="grid" aria-label="Meses">
                {MESES_CORTOS.map((etiqueta, idx) => {
                  const mesNum = idx + 1;
                  const bloq = mesDeshabilitado(anioVista, mesNum);
                  const seleccionado = mesNum === mesVista;
                  return (
                    <button
                      key={etiqueta}
                      type="button"
                      disabled={bloq}
                      aria-pressed={seleccionado}
                      aria-label={`${MESES_LARGOS[idx]} de ${anioVista}`}
                      className={`${styles.monthCell} ${
                        seleccionado ? styles.monthCellSelected : ""
                      }`}
                      onClick={() => {
                        setMesVista(mesNum);
                        setModo("dias");
                      }}
                    >
                      {etiqueta}
                    </button>
                  );
                })}
              </div>
            </>
          )}

          <div className={styles.popoverFooter}>
            <div className={styles.footerLeft}>
              {hoyPermitido && valorActual !== hoyLocal && (
                <button
                  type="button"
                  className="btn btn-ghost btn-xs"
                  onClick={() => {
                    emitirCambio(hoyLocal);
                    setAbierto(false);
                  }}
                >
                  Hoy
                </button>
              )}
              {!required && valorActual && (
                <button
                  type="button"
                  className="btn btn-ghost btn-xs"
                  onClick={() => {
                    emitirCambio("");
                    setAbierto(false);
                  }}
                >
                  Limpiar
                </button>
              )}
            </div>
            <button
              type="button"
              className="btn btn-secondary btn-xs"
              onClick={() => setAbierto(false)}
            >
              Cerrar
            </button>
          </div>
        </div>
      )}
    </div>
  );
}
