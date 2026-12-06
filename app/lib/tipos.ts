// Tipos compartidos entre la pantalla principal y las pantallas de Patrimonio y Tasas.

export interface Moneda {
  codigo: string;
  nombre: string;
  simbolo: string;
  decimales: number;
}

export interface Cuenta {
  id: string;
  nombre: string;
  tipo: string;
  moneda: string;
  saldo: {
    cantidad: string;
    moneda: string;
  };
}

export interface SubtotalMoneda {
  codigo: string;
  simbolo: string;
  subtotal: string;
}

export interface ResumenCuentas {
  cuentas: Cuenta[];
  subtotales: SubtotalMoneda[];
}

export interface ErrorDominio {
  campo: string;
  mensaje: string;
}

export interface Categoria {
  nombre: string;
  tipo: "ingreso" | "gasto";
}

// --- Entrega 9: categorías y subcategorías ---

export type TipoCategoria = "ingreso" | "gasto";

// Una fila del árbol de categorías (lista plana; la jerarquía se arma con padreId).
// La interfaz solo presenta: el núcleo Rust decide cuándo hay hermanas duplicadas.
export interface CategoriaNodo {
  id: string;
  nombre: string;
  tipo: TipoCategoria;
  padreId: string | null; // null = categoría; con valor = subcategoría
  archivada: boolean;
  hermanaDuplicada: boolean; // otra hermana activa tiene el mismo nombre
}

// Categoría con sus subcategorías, ya agrupada para pintarla en dos niveles.
export interface CategoriaConHijas {
  categoria: CategoriaNodo;
  subcategorias: CategoriaNodo[];
}

export interface Movimiento {
  id: string;
  fecha: string;
  tipo: "ingreso" | "gasto" | "ajuste";
  categoria: string;
  nota?: string;
  monto: string;
  montoVigente: string;
  corregido: boolean;
  esAjuste: boolean;
  referenciaId?: string;
  esGastoDeGrupo?: boolean;
}

export interface DetalleCuenta {
  saldoActual: string;
  composicion: {
    inicial: string;
    ingresos: string;
    gastos: string;
    ajustes: string;
  };
  movimientos: Movimiento[];
}

export type Pantalla =
  "cuentas" | "categorias" | "patrimonio" | "tasas" | "informes" | "social" | "respaldo" | "version";

export type TipoInforme = "patrimonio" | "gastos" | "evolucion";

export interface Tasa {
  id: string;
  origen: string;
  destino: string;
  valor: string;
  fecha: string;
  fuente: string;
}

export type TasaUsada = Omit<Tasa, "id">;

// Subtotal por moneda con su conversión a la moneda base
// (los campos extra llegan solo desde consultar_patrimonio)
export interface SubtotalPatrimonio extends SubtotalMoneda {
  tasa?: TasaUsada | null;
  inversa?: boolean;
  enBase?: string | null;
}

export interface FilaPatrimonio {
  cuentaId: string;
  nombre: string;
  moneda: string;
  saldo: string;
  tasa: TasaUsada | null;
  inversa: boolean;
  enBase: string | null;
}

export interface Patrimonio {
  monedaBase: string;
  fecha: string;
  filas: FilaPatrimonio[];
  subtotales: SubtotalPatrimonio[];
  total: string | null;
  faltantes: { origen: string; destino: string }[];
}

export interface PropsPantalla {
  onVolver: () => void;
  onIr: () => void;
}

// --- Entrega 7 ---
export interface ResultadoSync {
  ultimaSincronizacion: string | null;
  aplicados: number;
}

export interface PendienteAplicar {
  id: string; // id del evento de origen (eventos_usuario.id)
  gasto_id: string;
  grupo_id: string;
  concepto: string;
  fecha: string;
  moneda: string;
  monto_parte: string;
  recibio_residuo: boolean;
}

export interface GastoEnCola {
  clave: string; // Idempotency-Key (claves_gastos.clave)
  grupo_id: string;
  concepto: string;
  monto: string;
  estado: "pendiente" | "rechazado";
  motivo: string | null;
}

// --- Entrega 8: Respaldo y Sincronización Personal ---
export interface ResumenExportacion {
  ruta: string;
  cantidadEventos: number;
  cifrado: boolean;
  fechaExportacion: string;
}

export interface EventoRechazado {
  eventoId: string;
  motivo: string;
  resuelto: boolean;
  tipo: string;
}

export interface ResultadoFusion {
  nuevos: number;
  yaExistian: number;
  rechazados: EventoRechazado[];
}

export type TipoDestinoSync = "carpeta" | "git";

export interface EstadoConfigSyncPersonal {
  configurado: boolean;
  dispositivoId: string;
  tipo: TipoDestinoSync | null;
  destino: string | null;
  rama: string | null;
  usuarioGit: string | null;
  tieneFrase: boolean;
  tieneCredencialGit: boolean;
  ultimaSincronizacion: string | null;
}

export interface InformeSyncPersonal {
  enviados: number;
  recibidos: number;
  yaExistian: number;
  rechazados: EventoRechazado[];
  ultimaSincronizacion: string;
}

// --- Entrega 10: informes ---

// Filtros comunes a los tres informes.
export interface FiltrosInforme {
  desde: string; // YYYY-MM-DD
  hasta: string; // YYYY-MM-DD
  cuentaId: string | null; // null = todas las cuentas
}

// Tasa que falta para valorar un punto en moneda base.
export interface TasaFaltante {
  origen: string;
  destino: string;
  fecha: string; // YYYY-MM-DD
}

// Valor de un mes. Si falta una tasa, valor = null y el punto no se dibuja.
export interface PuntoMensual {
  mes: string; // YYYY-MM
  valor: string | null;
  tasaFaltante: TasaFaltante | null;
}

// RF-INF-01: composición actual (la de la Entrega 4) + evolución al cierre de cada mes.
export interface InformePatrimonio {
  monedaBase: string;
  evolucion: PuntoMensual[];
}

export interface GastoSubcategoria {
  id: string;
  nombre: string;
  total: string | null;
}

export type EstadoPresupuesto = "normal" | "riesgo" | "excedido";

// RF-INF-02: barras por categoría, con presupuesto si existe.
export interface GastoCategoria {
  id: string;
  nombre: string;
  total: string | null;
  presupuesto: string | null;
  estadoPresupuesto: EstadoPresupuesto | null; // lo calcula Rust
  subcategorias: GastoSubcategoria[];
}

export interface InformeGastos {
  monedaBase: string;
  total: string | null; // null si falta alguna tasa
  categorias: GastoCategoria[];
  faltantes: TasaFaltante[];
}

// RF-INF-03: ingresos, gastos y neto por mes.
export interface MesEvolucion {
  mes: string; // YYYY-MM
  ingresos: string | null;
  gastos: string | null;
  neto: string | null;
  tasaFaltante: TasaFaltante | null;
}

export interface InformeEvolucion {
  monedaBase: string;
  totalIngresos: string | null; // null si falta alguna tasa
  totalGastos: string | null;
  totalNeto: string | null;
  meses: MesEvolucion[];
}