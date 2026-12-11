"use client";

import { useId } from "react";

interface LogoCuentasClarasProps {
  size?: "xs" | "sm" | "md" | "lg";
  decorativo?: boolean;
  titulo?: string;
}

const DIMENSIONES: Record<
  NonNullable<LogoCuentasClarasProps["size"]>,
  number
> = {
  xs: 24,
  sm: 30,
  md: 38,
  lg: 56,
};

/**
 * Símbolo propio de Cuentas Claras: doble arco "CC" sobre tarjeta de libro
 * local en paleta índigo (#4f46e5 → #3730a3) con insignia esmeralda de claridad.
 */
export default function LogoCuentasClaras({
  size = "md",
  decorativo = true,
  titulo = "Logo de Cuentas Claras",
}: LogoCuentasClarasProps) {
  const uid = useId().replace(/:/g, "");
  const gradBgId = `cc-bg-${uid}`;
  const gradAccentId = `cc-accent-${uid}`;
  const px = DIMENSIONES[size];

  return (
    <svg
      width={px}
      height={px}
      viewBox="0 0 512 512"
      className={`brand-logo-svg brand-logo-${size}`}
      role={decorativo ? undefined : "img"}
      aria-hidden={decorativo ? true : undefined}
      aria-label={decorativo ? undefined : titulo}
    >
      {!decorativo && <title>{titulo}</title>}
      <defs>
        <linearGradient id={gradBgId} x1="0" y1="0" x2="1" y2="1">
          <stop offset="0%" stopColor="#4f46e5" />
          <stop offset="100%" stopColor="#3730a3" />
        </linearGradient>
        <linearGradient id={gradAccentId} x1="0" y1="0" x2="1" y2="1">
          <stop offset="0%" stopColor="#34d399" />
          <stop offset="100%" stopColor="#10b981" />
        </linearGradient>
      </defs>
      <rect
        x="24"
        y="24"
        width="464"
        height="464"
        rx="112"
        fill={`url(#${gradBgId})`}
      />
      <rect
        x="24"
        y="24"
        width="464"
        height="464"
        rx="112"
        fill="none"
        stroke="#818cf8"
        strokeOpacity="0.35"
        strokeWidth="10"
      />
      <rect
        x="104"
        y="128"
        width="268"
        height="256"
        rx="44"
        fill="#ffffff"
        fillOpacity="0.14"
        stroke="#ffffff"
        strokeOpacity="0.28"
        strokeWidth="8"
      />
      <path
        d="M294 186 A 92 92 0 1 0 294 326"
        fill="none"
        stroke="#ffffff"
        strokeWidth="38"
        strokeLinecap="round"
      />
      <path
        d="M276 226 A 48 48 0 1 0 276 286"
        fill="none"
        stroke="#c7d2fe"
        strokeWidth="24"
        strokeLinecap="round"
      />
      <circle
        cx="364"
        cy="348"
        r="64"
        fill={`url(#${gradAccentId})`}
        stroke="#3730a3"
        strokeWidth="14"
      />
      <path
        d="M336 348 L356 368 L394 328"
        fill="none"
        stroke="#ffffff"
        strokeWidth="18"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  );
}
