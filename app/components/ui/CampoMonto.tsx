"use client";

import type { InputHTMLAttributes } from "react";

type Props = Omit<
  InputHTMLAttributes<HTMLInputElement>,
  "value" | "onChange" | "type"
> & {
  value: string;
  onValueChange: (valor: string) => void;
  decimales: number;
};

/** El valor que recibe y entrega es decimal canónico, nunca un número binario. */
export default function CampoMonto({
  value,
  onValueChange,
  decimales,
  className,
  ...props
}: Props) {
  const escala = Math.max(0, Math.min(8, decimales));
  const [entero = "0", fraccion = ""] = (value || "0").split(".");
  const precision = Math.max(escala, fraccion.length);
  const visible = `${entero.replace(/\B(?=(\d{3})+(?!\d))/g, ".")}${precision ? `,${fraccion.padEnd(precision, "0")}` : ""}`;
  const llevarCursorAlFinal = (campo: HTMLInputElement) => {
    const final = campo.value.length;
    if (campo.selectionStart !== final || campo.selectionEnd !== final) {
      campo.setSelectionRange(final, final);
    }
  };
  return (
    <input
      {...props}
      type="text"
      inputMode="numeric"
      className={`${className ?? ""} text-right`}
      value={visible}
      onMouseDown={(e) => {
        if (e.button !== 0 || e.currentTarget.disabled) return;
        e.preventDefault();
        e.currentTarget.focus();
        llevarCursorAlFinal(e.currentTarget);
      }}
      onFocus={(e) => llevarCursorAlFinal(e.currentTarget)}
      onMouseUp={(e) => llevarCursorAlFinal(e.currentTarget)}
      onSelect={(e) => llevarCursorAlFinal(e.currentTarget)}
      onKeyDown={(e) => {
        if (
          ["ArrowLeft", "ArrowRight", "Home", "End", "Delete"].includes(
            e.key,
          ) ||
          ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "a")
        ) {
          e.preventDefault();
          llevarCursorAlFinal(e.currentTarget);
        }
      }}
      onPaste={(e) => {
        const texto = e.clipboardData.getData("text").trim();
        const local =
          /^\d{1,3}(?:\.\d{3})*(?:,\d+)?$/.test(texto) ||
          /^\d+(?:,\d+)?$/.test(texto);
        const canonico = local
          ? texto.replace(/\./g, "").replace(",", ".")
          : texto;
        e.preventDefault();
        if (/^\d+(?:\.\d+)?$/.test(canonico)) onValueChange(canonico);
      }}
      onChange={(e) => {
        const digitos =
          e.target.value.replace(/\D/g, "").replace(/^0+/, "") || "0";
        const cantidad = digitos.padStart(escala + 1, "0");
        onValueChange(
          escala
            ? `${cantidad.slice(0, -escala)}.${cantidad.slice(-escala)}`
            : cantidad,
        );
      }}
    />
  );
}
