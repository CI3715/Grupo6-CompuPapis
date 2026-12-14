"use client";

import { useEffect, useRef, useState } from "react";

import { desplazarMes } from "@/lib/presupuestos";
import { obtenerClaseBadgeMoneda } from "@/lib/utilidades";

import styles from "./Presupuestos.module.css";

interface SelectorMesPresupuestosProps {
  mes: string;
  mesActual: string;
  monedaBase: string;
  cargando: boolean;
  onCambiarMes: (nuevoMes: string) => void;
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

function parsearMes(mesIso: string): { anio: number; mesNum: number } | null {
  const match = /^(\d{4})-(\d{2})$/.exec(mesIso.trim());
  if (!match) return null;
  const anio = Number(match[1]);
  const mesNum = Number(match[2]);
  if (mesNum < 1 || mesNum > 12) return null;
  return { anio, mesNum };
}

function construirMes(anio: number, mesNum: number): string {
  return `${String(anio).padStart(4, "0")}-${String(mesNum).padStart(2, "0")}`;
}

function etiquetaMesCapitalizada(mesIso: string): string {
  const parsed = parsearMes(mesIso);
  if (!parsed) return "Seleccionar mes";
  return `${MESES_LARGOS[parsed.mesNum - 1]} ${parsed.anio}`;
}

export default function SelectorMesPresupuestos({
  mes,
  mesActual,
  monedaBase,
  cargando,
  onCambiarMes,
}: SelectorMesPresupuestosProps) {
  const [abierto, setAbierto] = useState(false);
  const parsedActual = parsearMes(mes) ?? parsearMes(mesActual);
  const anioPorDefecto = parsedActual?.anio ?? new Date().getUTCFullYear();
  const [anioVista, setAnioVista] = useState(anioPorDefecto);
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

  const abrirOCerrar = () => {
    setAbierto((prev) => {
      if (!prev) {
        const destino = parsearMes(mes) ?? parsearMes(mesActual);
        if (destino) setAnioVista(destino.anio);
      }
      return !prev;
    });
  };

  const seleccionarMes = (nuevoMes: string) => {
    onCambiarMes(nuevoMes);
    setAbierto(false);
  };

  const anioReferencia = parsearMes(mesActual)?.anio ?? anioPorDefecto;
  const anioMin = Math.min(anioReferencia - 10, anioVista - 2);
  const anioMax = Math.max(anioReferencia + 3, anioVista + 2);
  const aniosDisponibles: number[] = [];
  for (let a = anioMax; a >= anioMin; a -= 1) {
    aniosDisponibles.push(a);
  }

  return (
    <section
      className={`card mb-4.5 flex flex-wrap items-center justify-between gap-3 ${styles.toolbarCard}`}
      aria-label="Selector de mes de consulta"
    >
      <div
        className={`flex flex-wrap items-center gap-2.5 ${styles.monthControls}`}
      >
        <div className={styles.monthPickerWrap} ref={contenedorRef}>
          <div className={styles.monthStepper}>
            <button
              type="button"
              className={styles.stepperArrow}
              aria-label="Consultar mes anterior"
              title="Mes anterior"
              onClick={() => onCambiarMes(desplazarMes(mes, -1))}
              disabled={!mes || cargando}
            >
              ‹
            </button>

            <button
              id="mes-presupuesto"
              type="button"
              className={styles.monthTrigger}
              aria-label={`Cambiar mes de presupuesto (${etiquetaMesCapitalizada(mes)})`}
              aria-haspopup="dialog"
              aria-expanded={abierto}
              disabled={!mes}
              onClick={abrirOCerrar}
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
              <span suppressHydrationWarning>
                {etiquetaMesCapitalizada(mes)}
              </span>
              <span
                className={`${styles.chevron} ${abierto ? styles.chevronOpen : ""}`}
                aria-hidden="true"
              >
                ▾
              </span>
            </button>

            <button
              type="button"
              className={styles.stepperArrow}
              aria-label="Consultar mes siguiente"
              title="Mes siguiente"
              onClick={() => onCambiarMes(desplazarMes(mes, 1))}
              disabled={!mes || cargando}
            >
              ›
            </button>
          </div>

          {abierto && (
            <div
              className={styles.popover}
              role="dialog"
              aria-label="Elegir mes y año"
            >
              <div className={styles.popoverHeader}>
                <button
                  type="button"
                  className={styles.yearArrow}
                  aria-label="Año anterior"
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
                  className={styles.yearArrow}
                  aria-label="Año siguiente"
                  onClick={() => setAnioVista((a) => a + 1)}
                >
                  ›
                </button>
              </div>

              <div className={styles.monthsGrid} role="grid" aria-label="Meses">
                {MESES_CORTOS.map((etiqueta, idx) => {
                  const valor = construirMes(anioVista, idx + 1);
                  const seleccionado = valor === mes;
                  const esMesActual = valor === mesActual;
                  return (
                    <button
                      key={valor}
                      type="button"
                      className={`${styles.monthCell} ${
                        seleccionado ? styles.monthCellSelected : ""
                      } ${
                        esMesActual && !seleccionado
                          ? styles.monthCellCurrent
                          : ""
                      }`}
                      aria-pressed={seleccionado}
                      aria-label={`${MESES_LARGOS[idx]} de ${anioVista}`}
                      onClick={() => seleccionarMes(valor)}
                    >
                      {etiqueta}
                    </button>
                  );
                })}
              </div>

              <div className={styles.popoverFooter}>
                {mesActual && mes !== mesActual ? (
                  <button
                    type="button"
                    className="btn btn-ghost btn-xs"
                    onClick={() => seleccionarMes(mesActual)}
                  >
                    Ir al mes actual
                  </button>
                ) : (
                  <span className={styles.popoverHint}>Mes en curso</span>
                )}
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

        {mesActual && mes !== mesActual && (
          <button
            type="button"
            className="btn btn-ghost btn-sm"
            onClick={() => onCambiarMes(mesActual)}
          >
            Mes actual
          </button>
        )}
      </div>

      <div className="flex items-center gap-2">
        <span className={obtenerClaseBadgeMoneda(monedaBase)}>
          Moneda base: {monedaBase}
        </span>
      </div>
    </section>
  );
}
