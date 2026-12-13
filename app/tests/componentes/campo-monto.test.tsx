import { useState } from "react";
import { afterEach, expect, it } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import CampoMonto from "@/components/ui/CampoMonto";

afterEach(cleanup);

function Formulario({ decimales }: { decimales: number }) {
  const [monto, setMonto] = useState("");
  return (
    <>
      <CampoMonto
        aria-label="Monto"
        decimales={decimales}
        value={monto}
        onValueChange={setMonto}
      />
      <output data-testid="valor">{monto}</output>
    </>
  );
}

it("desplaza los dígitos y entrega el valor exacto al formulario", async () => {
  const usuario = userEvent.setup();
  render(<Formulario decimales={2} />);
  const campo = screen.getByLabelText("Monto") as HTMLInputElement;
  expect(campo.value).toBe("0,00");
  await usuario.type(campo, "2000");
  expect(campo.value).toBe("20,00");
  expect(screen.getByTestId("valor").textContent).toBe("20.00");
  await usuario.type(campo, "00");
  expect(campo.value).toBe("2.000,00");
  await usuario.keyboard("{Backspace}");
  expect(campo.value).toBe("200,00");
});

it("respeta ocho decimales sin convertir a número binario", async () => {
  const usuario = userEvent.setup();
  render(<Formulario decimales={8} />);
  const campo = screen.getByLabelText("Monto") as HTMLInputElement;
  await usuario.type(campo, "1");
  expect(campo.value).toBe("0,00000001");
  expect(screen.getByTestId("valor").textContent).toBe("0.00000001");
});

it("permite monedas sin decimales", async () => {
  const usuario = userEvent.setup();
  render(<Formulario decimales={0} />);
  const campo = screen.getByLabelText("Monto") as HTMLInputElement;
  expect(campo.value).toBe("0");
  await usuario.type(campo, "1234");
  expect(campo.value).toBe("1.234");
  expect(screen.getByTestId("valor").textContent).toBe("1234");
});

it("mantiene el cursor al final al enfocar y al intentar moverlo", async () => {
  const usuario = userEvent.setup();
  render(<Formulario decimales={2} />);
  const campo = screen.getByLabelText("Monto") as HTMLInputElement;
  await usuario.click(campo);
  await usuario.type(campo, "1000");
  campo.setSelectionRange(1, 1);
  fireEvent.select(campo);
  expect(campo.selectionStart).toBe(campo.value.length);
  await usuario.keyboard("{ArrowLeft}2");
  expect(campo.value).toBe("100,02");
  await usuario.keyboard("{Backspace}");
  expect(campo.value).toBe("10,00");
  campo.blur();
  campo.setSelectionRange(0, 0);
  campo.focus();
  expect(campo.selectionStart).toBe(campo.value.length);
});

it("enfoca al final desde la pulsación sin permitir que el clic recoloque el cursor", () => {
  render(<Formulario decimales={2} />);
  const campo = screen.getByLabelText("Monto") as HTMLInputElement;
  const evento = new MouseEvent("mousedown", {
    button: 0,
    bubbles: true,
    cancelable: true,
  });
  campo.dispatchEvent(evento);
  expect(evento.defaultPrevented).toBe(true);
  expect(document.activeElement).toBe(campo);
  expect(campo.selectionStart).toBe(campo.value.length);
});

it("acepta un importe venezolano pegado sin perder precisión", async () => {
  const usuario = userEvent.setup();
  render(<Formulario decimales={8} />);
  const campo = screen.getByLabelText("Monto") as HTMLInputElement;
  await usuario.click(campo);
  await usuario.paste("9.007.199.254.740,12345678");
  expect(campo.value).toBe("9.007.199.254.740,12345678");
  expect(screen.getByTestId("valor").textContent).toBe(
    "9007199254740.12345678",
  );
});
