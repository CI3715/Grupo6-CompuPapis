import { afterEach, expect, it, vi } from "vitest";
import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import RespaldoView from "@/features/respaldo/RespaldoView";

const { invoke } = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke }));

afterEach(() => {
  cleanup();
  vi.resetAllMocks();
});

it("mantiene separados los destinos y frases y permite mostrar los secretos", async () => {
  invoke.mockImplementation(async (comando: string) =>
    comando === "obtener_config_sync_personal"
      ? { configurado: false, tipo: null }
      : "",
  );
  const user = userEvent.setup();
  render(<RespaldoView alCambiarLibro={vi.fn()} />);
  await user.click(
    screen.getByRole("tab", { name: "Sincronizar mis dispositivos" }),
  );
  expect(await screen.findByText(/Configura un destino y guarda/)).toBeTruthy();
  await user.type(
    screen.getByLabelText("Ruta local de la carpeta compartida"),
    "/tmp/libro",
  );
  await user.type(
    screen.getByLabelText(/Frase de paso de cifrado/),
    "frase carpeta",
  );
  await user.click(screen.getByRole("button", { name: "Repositorio Git" }));
  expect(
    (screen.getByLabelText(/URL del repositorio/) as HTMLInputElement).value,
  ).toBe("");
  expect(
    (screen.getByLabelText(/Frase de paso de cifrado/) as HTMLInputElement)
      .value,
  ).toBe("");
  await user.type(
    screen.getByLabelText(/URL del repositorio/),
    "https://github.com/u/r.git",
  );
  await user.type(
    screen.getByLabelText(/Token \/ Contraseña Git/),
    "token-secreto",
  );
  await user.type(
    screen.getByLabelText(/Frase de paso de cifrado/),
    "frase git",
  );
  const token = screen.getByLabelText(
    /Token \/ Contraseña Git/,
  ) as HTMLInputElement;
  expect(token.type).toBe("password");
  await user.click(
    screen.getByRole("button", { name: "Mostrar token de Git" }),
  );
  expect(token.type).toBe("text");
  await user.click(screen.getByRole("button", { name: "Carpeta compartida" }));
  expect(
    (
      screen.getByLabelText(
        "Ruta local de la carpeta compartida",
      ) as HTMLInputElement
    ).value,
  ).toBe("/tmp/libro");
  expect(
    (screen.getByLabelText(/Frase de paso de cifrado/) as HTMLInputElement)
      .value,
  ).toBe("frase carpeta");
  await user.click(screen.getByRole("button", { name: "Repositorio Git" }));
  expect(
    (screen.getByLabelText(/URL del repositorio/) as HTMLInputElement).value,
  ).toBe("https://github.com/u/r.git");
  expect(
    (screen.getByLabelText(/Frase de paso de cifrado/) as HTMLInputElement)
      .value,
  ).toBe("frase git");
  expect(
    (screen.getByLabelText(/Token \/ Contraseña Git/) as HTMLInputElement).type,
  ).toBe("password");
});

it("solicita la frase al cambiar el tipo de destino configurado", async () => {
  invoke.mockImplementation(async (comando: string) =>
    comando === "obtener_config_sync_personal"
      ? {
          configurado: true,
          tipo: "carpeta",
          destino: "/tmp/libro",
          tieneFrase: true,
        }
      : "",
  );
  const user = userEvent.setup();
  render(<RespaldoView alCambiarLibro={vi.fn()} />);
  await user.click(
    screen.getByRole("tab", { name: "Sincronizar mis dispositivos" }),
  );
  await screen.findByDisplayValue("/tmp/libro");
  await user.click(screen.getByRole("button", { name: "Repositorio Git" }));
  await user.type(
    screen.getByLabelText(/URL del repositorio/),
    "https://github.com/u/r.git",
  );
  await user.click(
    screen.getByRole("button", { name: "Guardar configuración" }),
  );
  expect(screen.getByRole("alert").textContent).toContain(
    "Escribe la frase de cifrado",
  );
  expect(invoke).not.toHaveBeenCalledWith(
    "guardar_config_sync_personal",
    expect.anything(),
  );
});
