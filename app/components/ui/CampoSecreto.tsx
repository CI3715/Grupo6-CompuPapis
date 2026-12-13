"use client";

import { useState, type InputHTMLAttributes } from "react";

export default function CampoSecreto({
  nombre,
  className,
  ...props
}: InputHTMLAttributes<HTMLInputElement> & { nombre: string }) {
  const [visible, setVisible] = useState(false);
  return (
    <div className="flex w-full items-stretch gap-2">
      <input
        {...props}
        type={visible ? "text" : "password"}
        className={`${className ?? ""} min-w-0 flex-1`}
      />
      <button
        type="button"
        className="btn btn-secondary btn-sm shrink-0"
        aria-label={`${visible ? "Ocultar" : "Mostrar"} ${nombre}`}
        aria-pressed={visible}
        onClick={() => setVisible(!visible)}
      >
        {visible ? "Ocultar" : "Mostrar"}
      </button>
    </div>
  );
}
