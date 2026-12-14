"use client";

import { useAppContext } from "@/app/AppProvider";
import AuthView from "@/features/auth/AuthView";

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
      <AuthView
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
