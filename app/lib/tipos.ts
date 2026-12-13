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
  id?: string;
  nombre: string;
  tipo: "ingreso" | "gasto";
  padreId?: string | null;
  nombrePadre?: string | null;
  archivada?: boolean;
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
  | "cuentas"
  | "categorias"
  | "presupuestos"
  | "informe" // Entrega 9: gasto por categoría con presupuestos
  | "informes" // Entrega 10: patrimonio, gastos y evolución con gráficas
  | "patrimonio"
  | "tasas"
  | "social"
  | "respaldo"
  | "version"; // Acerca de

export type TipoInforme = "patrimonio" | "gastos" | "evolucion";

export interface Tasa {
  id: string;
  origen: string;
  destino: string;
  valor: string;
  fecha: string;
  vigenteDesde?: string | null;
  vigenteHasta?: string | null;
  fuente: string;
}

export interface DatosFormularioTasa {
  origen?: string;
  destino?: string;
  valor?: string;
  fecha?: string;
  vigenteDesde?: string;
  vigenteHasta?: string;
  fuente?: string;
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
  conflictosPendientes: EventoRechazado[];
  ultimaSincronizacion: string;
}

// --- Entrega 9: Sugerencias automáticas y categoría por grupo ---
export type OrigenSugerencia =
  "historial_exacto" | "historial_palabras" | "diccionario";

export interface SugerenciaCategoria {
  /** Valor de la categoría (nombre o ruta "Padre › Subcategoría"). */
  categoriaValor: string;
  /** Etiqueta legible para mostrar en la interfaz. */
  etiqueta: string;
  /** Nombre de la categoría padre cuando se sugiere una subcategoría. */
  categoriaPadre?: string | null;
  /** Motivo claro que explica por qué se propuso esa categoría. */
  motivo: string;
  origen: OrigenSugerencia;
}

export interface MovimientoHistorialSugerencia {
  nota: string;
  categoriaValor: string;
  categoriaEtiqueta: string;
  fecha: string;
  orden: number;
}

export interface ConfigCategoriaGrupo {
  grupoId: string;
  /** Etiqueta efectiva mostrada al usuario ("Otros gastos" cuando no hay elección). */
  categoriaMostrada: string;
  /** Valor elegido por el usuario, o null si usa el valor por defecto. */
  categoriaElegida: string | null;
  esPorDefecto: boolean;
}

// --- Entrega 9: Presupuestos mensuales, informe de gastos y avisos ---

export interface MontoMoneda {
  cantidad: string;
  moneda: string;
}

export interface PresupuestoMensual {
  categoriaId: string;
  categoriaNombre: string;
  monto: MontoMoneda;
  umbralAviso: number;
  vigenteDesde: string;
}

export interface TasaFaltanteGasto {
  origen: string;
  destino: string;
  fecha: string;
  mensaje: string;
}

export interface TasaAplicadaGasto {
  origen: string;
  destino: string;
  valor: string;
  fecha: string;
  inversa: boolean;
}

export interface GastoValorado {
  movimientoId: string;
  fecha: string;
  categoriaId: string;
  montoOriginal: MontoMoneda;
  montoEnBase: string;
  tasaAplicada: TasaAplicadaGasto | null;
  esGastoDeGrupo: boolean;
}

export interface ResumenGastoMensual {
  categoriaId: string;
  categoriaNombre: string;
  mes: string;
  monedaBase: string;
  totalEnBase: MontoMoneda | null;
  subtotalesPorMoneda: SubtotalMoneda[];
  cantidadGastos: number;
  tasasFaltantes: TasaFaltanteGasto[];
  detalle: GastoValorado[];
}

export type EstadoPresupuesto = "en_orden" | "cerca_del_limite" | "excedido";

export type ResultadoAvancePresupuesto =
  | {
      tipo: "calculado";
      gastadoEnBase: MontoMoneda;
      porcentajeMostrado: number;
      estado: EstadoPresupuesto;
      montoExcedido: MontoMoneda | null;
    }
  | {
      tipo: "pendiente_por_tasas_faltantes";
      tasasFaltantes: TasaFaltanteGasto[];
      subtotalesPorMoneda: SubtotalMoneda[];
    };

export interface AvancePresupuestoMensual {
  presupuesto: PresupuestoMensual;
  gasto: ResumenGastoMensual;
  resultado: ResultadoAvancePresupuesto;
}

export interface PresupuestoEnInforme {
  limite: MontoMoneda;
  umbralAviso: number;
  resultado: ResultadoAvancePresupuesto;
}

export interface FilaSubcategoriaInforme {
  categoriaId: string;
  categoriaNombre: string;
  archivada: boolean;
  totalEnBase: MontoMoneda | null;
  subtotalesPorMoneda: SubtotalMoneda[];
  cantidadGastos: number;
  tasasFaltantes: TasaFaltanteGasto[];
  presupuesto: PresupuestoEnInforme | null;
}

export interface FilaCategoriaInforme {
  categoriaId: string;
  categoriaNombre: string;
  archivada: boolean;
  totalEnBase: MontoMoneda | null;
  subtotalesPorMoneda: SubtotalMoneda[];
  cantidadGastos: number;
  tasasFaltantes: TasaFaltanteGasto[];
  presupuesto: PresupuestoEnInforme | null;
  subcategorias: FilaSubcategoriaInforme[];
}

export interface InformeGastosPorCategoria {
  desde: string;
  hasta: string;
  cuentaId: string | null;
  cuentaNombre: string | null;
  monedaBase: string;
  presupuestosAplicables: boolean;
  totalGeneralEnBase: MontoMoneda | null;
  subtotalesGeneralesPorMoneda: SubtotalMoneda[];
  cantidadGastos: number;
  tasasFaltantes: TasaFaltanteGasto[];
  categorias: FilaCategoriaInforme[];
}

export type TipoAvisoPresupuesto = "cerca_del_limite" | "excedido";

export interface AvisoPresupuesto {
  categoriaId: string;
  categoriaNombre: string;
  mes: string;
  tipo: TipoAvisoPresupuesto;
  gastadoEnBase: MontoMoneda;
  limite: MontoMoneda;
  porcentajeMostrado: number;
  umbralAviso: number;
  montoExcedido: MontoMoneda | null;
  mensaje: string;
}

export interface ResultadoRegistroMovimiento extends DetalleCuenta {
  avisosPresupuesto?: AvisoPresupuesto[];
}

// --- Entrega 10: informes ---
// Forma exacta del JSON que arma app/crates/aplicacion/src/datos_graficas.rs.
// Los montos llegan como texto decimal con punto; "0" es un dato válido y
// null significa que falta una tasa (no se dibuja y no se trata como 0).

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
  mensaje?: string;
}

// Todos los avisos de un mes (el backend manda la lista completa en `faltantes`).
export interface AvisoMesTasas {
  mes: string; // YYYY-MM
  faltantes: TasaFaltante[];
}

// Valor de un mes. Si falta una tasa, valor = null y el punto no se dibuja.
export interface PuntoMensual {
  mes: string; // YYYY-MM
  fecha: string; // YYYY-MM-DD (fecha del cierre)
  valor: string | null;
  tasaFaltante: TasaFaltante | null; // primer aviso, por compatibilidad
  faltantes: TasaFaltante[]; // todos los avisos
}

export interface PatrimonioPorCuenta {
  id: string;
  nombre: string;
  moneda: string;
  saldo: string; // en la moneda de la cuenta
  valor: string | null; // en moneda base
}

export interface PatrimonioPorMoneda {
  moneda: string;
  saldo: string; // en la moneda original
  valor: string | null; // en moneda base
  tasa: TasaUsada | null;
  inversa: boolean;
}

// RF-INF-01: evolución al cierre de cada mes + composición al final del rango.
// porCuenta y porMoneda ya vienen filtrados por cuenta desde Rust.
export interface InformePatrimonio {
  monedaBase: string;
  sinDatos: boolean;
  evolucion: PuntoMensual[];
  saldoAlFinal: PuntoMensual; // saldo hasta `hasta`, aunque el mes no haya cerrado
  porCuenta: PatrimonioPorCuenta[];
  porMoneda: PatrimonioPorMoneda[];
  monedas: Moneda[];
}

// Estado que calcula Rust para las gráficas (distinto del de la Entrega 9).
export type EstadoPresupuestoGrafica = "normal" | "riesgo" | "excedido";

// Presupuesto de una categoría. Solo se compara en la misma escala que la
// gráfica cuando está en moneda base (valorEnBase); si no, se muestra aparte.
export interface DetallePresupuesto {
  valorEnBase: string | null;
  limite: string; // en la moneda del presupuesto
  moneda: string;
  gastado: string | null;
  estado: EstadoPresupuestoGrafica | null;
  umbralAviso: number;
  faltantes: TasaFaltante[];
}

export interface GastoSubcategoria {
  id: string;
  nombre: string;
  total: string | null;
  presupuesto: string | null;
  estadoPresupuesto: EstadoPresupuestoGrafica | null;
  detallePresupuesto: DetallePresupuesto | null;
  faltantes: TasaFaltante[];
}

// RF-INF-02: barras por categoría, con presupuesto si existe.
export interface GastoCategoria {
  id: string;
  nombre: string;
  total: string | null;
  presupuesto: string | null; // límite en moneda base, o null
  estadoPresupuesto: EstadoPresupuestoGrafica | null; // lo calcula Rust
  detallePresupuesto: DetallePresupuesto | null;
  subcategorias: GastoSubcategoria[];
  faltantes: TasaFaltante[];
}

export interface LimiteMensual {
  categoriaId: string;
  limite: string;
  moneda: string;
  umbralAviso: number;
}

export interface LimitesDelMes {
  mes: string; // YYYY-MM
  presupuestos: LimiteMensual[];
}

export interface FaltantesPresupuesto {
  categoriaId: string;
  meses: AvisoMesTasas[];
}

export interface InformeGastos {
  monedaBase: string;
  desde: string;
  hasta: string;
  sinDatos: boolean; // no hubo gastos en el rango (lo decide Rust)
  total: string | null; // null si falta alguna tasa
  categorias: GastoCategoria[];
  faltantes: TasaFaltante[];
  faltantesPorMes: AvisoMesTasas[];
  faltantesPresupuestos: FaltantesPresupuesto[];
  limitesPorMes: LimitesDelMes[]; // límites originales, nunca sumados
  presupuestosAplicables: boolean; // false: el rango abarca varios meses
  subtotalesPorMoneda: SubtotalMoneda[]; // originales, sin convertir
}

export interface MontoPorMoneda {
  moneda: string;
  ingresos: string;
  gastos: string;
  neto: string;
}

// RF-INF-03: ingresos, gastos y neto por mes.
export interface MesEvolucion {
  mes: string; // YYYY-MM
  desde: string;
  hasta: string;
  cantidadMovimientos: number;
  ingresos: string | null;
  gastos: string | null;
  neto: string | null;
  tasaFaltante: TasaFaltante | null; // primer aviso, por compatibilidad
  faltantes: TasaFaltante[]; // todos los avisos
  porMoneda: MontoPorMoneda[]; // montos originales, sirven si falta una tasa
}

export interface InformeEvolucion {
  monedaBase: string;
  decimalesBase: number;
  sinDatos: boolean; // ningún mes tuvo movimientos (lo decide Rust)
  totalIngresos: string | null; // null si falta alguna tasa
  totalGastos: string | null;
  totalNeto: string | null;
  meses: MesEvolucion[];
}
