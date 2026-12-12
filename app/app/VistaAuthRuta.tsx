"use client";

import { useAppContext } from "@/app/AppProvider";
import { AuthScreens } from "@/app/authSection";

interface VistaAuthRutaProps {
  vista: "login" | "registro" | "perfil";
}

export default function VistaAuthRuta({ vista }: VistaAuthRutaProps) {
  const {
    usuarioSesion,
    autenticarUsuario,
    manejarCerrarSesion,
    marcarSesionVencida,
    irAAuth,
  } = useAppContext();

  const vistaEfectiva = vista === "perfil" && !usuarioSesion ? "login" : vista;

  return (
    <div className="page-view page-view-auth">
      <AuthScreens
        vista={vistaEfectiva}
        usuario={usuarioSesion}
        onCambiarVista={irAAuth}
        onAutenticado={autenticarUsuario}
        onCerrarSesion={() => void manejarCerrarSesion()}
        onSesionVencida={marcarSesionVencida}
      />
    </div>
  );
}
