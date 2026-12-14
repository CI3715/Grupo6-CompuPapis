/**
 * Motor local y determinista de sugerencias de categoría (RF-INF-06, Sección 2.4)
 * y resolución de categoría por defecto en grupos (Sección 2.1).
 *
 * Todo se ejecuta 100% en el dispositivo: ninguna palabra de compra sale hacia
 * el servidor ni a servicios externos (RNF-02, RNF-03, INV-16).
 */

export {
  CATEGORIA_DEFECTO_GRUPO,
  etiquetaCategoria,
  extraerPalabrasSignificativas,
  normalizarTextoCompra,
} from "./sugerencias/normalizacion.ts";
export {
  DATOS_PRUEBA_HISTORIAL,
  DATOS_PRUEBA_SUBCATEGORIAS,
  DICCIONARIO_FABRICA,
  type ReglaDiccionario,
} from "./sugerencias/diccionario.ts";
export {
  construirIndiceSugerencias,
  sugerirCategoriaLocal,
  sugerirDesdeIndice,
  type IndiceSugerencias,
} from "./sugerencias/indice.ts";
export {
  aceptarSugerenciaActual,
  aplicarSugerenciaEnFormulario,
  categoriaCompatibleConBackend,
  combinarCategoriasConPrueba,
  listarCategoriasGastoActivas,
  resolverCategoriaGrupo,
  seleccionarCategoriaManual,
  type EstadoSeleccionCategoria,
} from "./sugerencias/formulario.ts";
export {
  claveCategoriaGrupo,
  guardarCategoriaGrupoLocal,
  leerCategoriaGrupoLocal,
  leerHistorialAprendidoLocal,
  normalizarCategoriaGrupo,
  registrarAprendizajeLocal,
  type StorageLike,
} from "./sugerencias/almacenamiento.ts";
