"use client";

import { useAppContext } from "@/app/AppProvider";
import SocialView from "@/features/social/SocialView";

export default function SocialPage() {
  const {
    usuarioSesion,
    sesionVencida,
    marcarSesionVencida,
    resumen,
    categorias,
    sync,
    cargarDatos,
    irAPantalla,
    irAAuth,
  } = useAppContext();

  return (
    <SocialView
      key={usuarioSesion?.id ?? "sin-sesion"}
      usuarioId={usuarioSesion?.id ?? ""}
      volver={() => irAPantalla("cuentas")}
      sesion={Boolean(usuarioSesion)}
      sesionVencida={sesionVencida}
      onSesionVencida={marcarSesionVencida}
      cuentas={resumen.cuentas}
      categorias={categorias.map((categoria) => ({
        ...categoria,
        nombrePadre:
          categorias.find((padre) => padre.id === categoria.padreId)?.nombre ??
          null,
      }))}
      sincronizar={sync.sincronizar}
      ultimaSync={sync.ultimaSync}
      alCambiarLibro={cargarDatos}
      iniciarSesion={() => irAAuth("login")}
    />
  );
}
