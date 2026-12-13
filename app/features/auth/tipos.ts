export interface UsuarioSesion {
  id: string;
  nombre_usuario: string;
  nombre_visible: string;
  correo: string;
  fecha_alta?: string;
  expira_en?: string;
  vencimiento?: string;
  id_sesion?: string;
}

export interface ErrorAuth {
  campo: string;
  mensaje: string;
}
