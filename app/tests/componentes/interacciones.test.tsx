import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import BarraSuperior from "@/components/layout/BarraSuperior";
import AvisoTasasFaltantes from "@/app/AvisoTasasFaltantes";
import FormularioTasa from "@/app/FormularioTasa";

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
  it("usa la mayor precisión del par de monedas para la tasa", async () => {
    const usuario = userEvent.setup();
    render(
      <FormularioTasa
        monedas={[
          { codigo: "USD", nombre: "Dólar", simbolo: "$", decimales: 2 },
          { codigo: "EUR", nombre: "Euro", simbolo: "€", decimales: 2 },
          { codigo: "BTC", nombre: "Bitcoin", simbolo: "BTC", decimales: 8 },
        ]}
        onCancelar={vi.fn()}
        onGuardado={vi.fn()}
      />,
    );
    const valor = screen.getByLabelText("Valor") as HTMLInputElement;
    await usuario.selectOptions(screen.getByLabelText("Moneda origen"), "USD");
    await usuario.selectOptions(screen.getByLabelText("Moneda destino"), "EUR");
    expect(valor.value).toBe("0,00");
    await usuario.selectOptions(screen.getByLabelText("Moneda destino"), "BTC");
    expect(valor.value).toBe("0,00000000");
  });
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
    await userEvent.type(screen.getByLabelText("Valor"), "4250");
    expect(screen.getByText("1 USD equivale a VES 42,50.")).toBeTruthy();
    await userEvent.type(screen.getByLabelText("Fuente"), "BCV");
    await userEvent.click(screen.getByRole("button", { name: "Guardar tasa" }));
    await waitFor(() => expect(actualizado).toHaveBeenCalledTimes(1));
    expect(invoke).toHaveBeenCalledWith(
      "registrar_tasa",
      expect.objectContaining({
        origen: "USD",
        destino: "VES",
        valor: "42.50",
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
    await userEvent.type(screen.getByLabelText("Valor"), "4200");
    await userEvent.type(screen.getByLabelText("Fuente"), "BCV");
    await userEvent.click(screen.getByRole("button", { name: "Guardar tasa" }));
    expect(await screen.findByRole("alert")).toBeTruthy();
    expect(screen.getByText("No se pudo guardar")).toBeTruthy();
    expect(actualizado).not.toHaveBeenCalled();
  });
});
