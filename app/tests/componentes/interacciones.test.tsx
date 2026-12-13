import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import BarraSuperior from "@/components/layout/BarraSuperior";
import AvisoTasasFaltantes from "@/app/AvisoTasasFaltantes";

const { invoke, refrescar } = vi.hoisted(() => ({
  invoke: vi.fn(),
  refrescar: vi.fn(),
}));
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
vi.mock("@/app/AppProvider", () => ({
  useAppContext: () => ({
    monedas: [
      { codigo: "USD", simbolo: "$" },
      { codigo: "VES", simbolo: "Bs." },
    ],
    refrescarVista: refrescar,
  }),
}));
vi.mock("next/link", () => ({
  default: ({ href, children, ...props }: React.ComponentProps<"a">) => (
    <a href={href} {...props}>
      {children}
    </a>
  ),
}));

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

describe("interacciones de la aplicación", () => {
  it("refresca desde la barra y evita otro clic mientras se actualiza", async () => {
    const click = vi.fn();
    const { rerender } = render(
      <BarraSuperior
        pantallaActual="cuentas"
        vistaAuth="ninguna"
        usuario={null}
        onRefrescarVista={click}
      />,
    );
    const boton = screen.getByRole("button", {
      name: "Refrescar vista actual",
    });
    await userEvent.click(boton);
    expect(click).toHaveBeenCalledTimes(1);
    rerender(
      <BarraSuperior
        pantallaActual="cuentas"
        vistaAuth="ninguna"
        usuario={null}
        onRefrescarVista={click}
        refrescandoVista
      />,
    );
    expect(boton.hasAttribute("disabled")).toBe(true);
    await userEvent.click(boton);
    expect(click).toHaveBeenCalledTimes(1);
  });

  it("registra una tasa faltante con la fecha indicada y actualiza el informe", async () => {
    invoke.mockResolvedValueOnce(undefined);
    const actualizado = vi.fn();
    render(
      <AvisoTasasFaltantes
        titulo="Tasa faltante"
        avisos={[
          {
            mes: "2026-01",
            faltantes: [{ origen: "USD", destino: "VES", fecha: "2026-01-31" }],
          },
        ]}
        onTasaRegistrada={actualizado}
      />,
    );
    await userEvent.click(
      screen.getByRole("button", { name: "Registrar tasa faltante" }),
    );
    expect(
      (screen.getByLabelText("Inicio de vigencia") as HTMLInputElement).value,
    ).toBe("2026-01-31");
    await userEvent.type(screen.getByLabelText("Valor"), "42,5");
    await userEvent.type(screen.getByLabelText("Fuente"), "BCV");
    await userEvent.click(screen.getByRole("button", { name: "Guardar tasa" }));
    await waitFor(() => expect(actualizado).toHaveBeenCalledTimes(1));
    expect(invoke).toHaveBeenCalledWith(
      "registrar_tasa",
      expect.objectContaining({
        origen: "USD",
        destino: "VES",
        valor: "42.5",
        vigenteDesde: "2026-01-31",
      }),
    );
    expect(screen.queryByRole("button", { name: "Guardar tasa" })).toBeNull();
  });

  it("mantiene el formulario abierto y muestra el error si falla el registro", async () => {
    invoke.mockRejectedValueOnce({
      campo: "fecha",
      mensaje: "No se pudo guardar",
    });
    const actualizado = vi.fn();
    render(
      <AvisoTasasFaltantes
        titulo="Tasa faltante"
        avisos={[
          {
            mes: "2026-01",
            faltantes: [{ origen: "USD", destino: "VES", fecha: "2026-01-31" }],
          },
        ]}
        onTasaRegistrada={actualizado}
      />,
    );
    await userEvent.click(
      screen.getByRole("button", { name: "Registrar tasa faltante" }),
    );
    await userEvent.type(screen.getByLabelText("Valor"), "42");
    await userEvent.type(screen.getByLabelText("Fuente"), "BCV");
    await userEvent.click(screen.getByRole("button", { name: "Guardar tasa" }));
    expect(await screen.findByRole("alert")).toBeTruthy();
    expect(screen.getByText("No se pudo guardar")).toBeTruthy();
    expect(actualizado).not.toHaveBeenCalled();
  });
});
