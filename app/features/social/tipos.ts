import { invoke } from "@tauri-apps/api/core";

export type Amigo = {
  id: string;
  usuario_id: string;
  nombre_usuario: string;
  nombre_visible: string;
};

export type Solicitud = {
  id: string;
  emisor_id: string;
  destinatario_id: string;
  nombre_usuario: string;
  nombre_visible: string;
};

export type Amistades = {
  amigos: Amigo[];
  enviadas: Solicitud[];
  recibidas: Solicitud[];
};

export type Grupo = {
  id: string;
  nombre: string;
  descripcion: string | null;
  moneda: string;
  actividad: string | null;
  es_admin: boolean;
};

export type Miembro = {
  id: string;
  nombre_usuario: string;
  nombre_visible: string;
  es_admin: boolean;
};

export type Parte = {
  usuario_id: string;
  nombre_usuario: string;
  monto: string;
  recibio_residuo: boolean | null;
};

export type Gasto = {
  id: string;
  pagado_por: string;
  concepto: string;
  monto: string;
  fecha: string;
  partes: Parte[];
};

export type Balance = {
  usuario_id: string;
  nombre_visible: string;
  nombre_usuario: string;
  pagado: string;
  corresponde: string;
  balance: string;
};

export type Detalle = Omit<Grupo, "es_admin"> & {
  miembros: Miembro[];
  gastos: Gasto[];
  balances: Balance[];
};

export type Grupos = { grupos: Grupo[]; invitaciones: Grupo[] };
export type Usuario = { nombre_usuario: string; nombre_visible: string };
export type SeccionSocial = "amigos" | "grupos";

export const llamarSocial = <T,>(accion: string, datos: object = {}) =>
  invoke<T>("operacion_social", { accion, datos });

export const errorTextoSocial = (error: unknown) =>
  typeof error === "object" && error !== null && "mensaje" in error
    ? String(error.mensaje)
    : "No se pudo completar la operación.";
