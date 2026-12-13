import type { Categoria, MovimientoHistorialSugerencia } from "../tipos";

/**
 * Diccionario de fábrica por categoría/subcategoría (Sección 2.4 paso 4).
 * Cada entrada puede apuntar a una subcategoría (ej. "Transporte › Gasolina")
 * con respaldo en su categoría padre ("Transporte") si aún no existen subcategorías.
 */
export interface ReglaDiccionario {
  palabras: string[];
  etiquetaPreferida: string;
  categoriaPadre: string;
}

export const DICCIONARIO_FABRICA: ReglaDiccionario[] = [
  {
    palabras: [
      "farmacia",
      "farmatodo",
      "locatel",
      "medicina",
      "medicamento",
      "medico",
      "doctor",
      "clinica",
      "hospital",
      "laboratorio",
      "consulta",
      "odontologo",
    ],
    etiquetaPreferida: "Salud",
    categoriaPadre: "Salud",
  },
  {
    palabras: ["gasolina", "combustible", "estacion", "bomba", "diesel"],
    etiquetaPreferida: "Transporte › Gasolina",
    categoriaPadre: "Transporte",
  },
  {
    palabras: [
      "taxi",
      "uber",
      "ridery",
      "yummy",
      "pasaje",
      "metro",
      "autobus",
      "transporte",
      "peaje",
    ],
    etiquetaPreferida: "Transporte › Taxi",
    categoriaPadre: "Transporte",
  },
  {
    palabras: [
      "mercado",
      "supermercado",
      "automercado",
      "bodegon",
      "abasto",
      "verduras",
      "frutas",
      "carniceria",
      "panaderia",
    ],
    etiquetaPreferida: "Alimentación › Mercado",
    categoriaPadre: "Alimentación",
  },
  {
    palabras: [
      "restaurante",
      "restaurant",
      "pizza",
      "hamburguesa",
      "almuerzo",
      "cena",
      "desayuno",
      "cafe",
      "cafeteria",
      "sushi",
      "arepa",
    ],
    etiquetaPreferida: "Alimentación › Restaurantes",
    categoriaPadre: "Alimentación",
  },
  {
    palabras: ["delivery", "pedidosya", "domicilio", "envio"],
    etiquetaPreferida: "Alimentación › Delivery",
    categoriaPadre: "Alimentación",
  },
  {
    palabras: [
      "internet",
      "electricidad",
      "luz",
      "agua",
      "telefono",
      "saldo",
      "cantv",
      "movistar",
      "digitel",
      "condominio",
      "alquiler",
      "gas",
    ],
    etiquetaPreferida: "Servicios",
    categoriaPadre: "Servicios",
  },
  {
    palabras: [
      "universidad",
      "colegio",
      "matricula",
      "curso",
      "libro",
      "libros",
      "cuaderno",
      "papeleria",
      "clases",
    ],
    etiquetaPreferida: "Educación",
    categoriaPadre: "Educación",
  },
  {
    palabras: [
      "cine",
      "netflix",
      "spotify",
      "concierto",
      "teatro",
      "juego",
      "videojuego",
      "steam",
      "disney",
      "entrada",
    ],
    etiquetaPreferida: "Entretenimiento",
    categoriaPadre: "Entretenimiento",
  },
];

/**
 * Datos de prueba basados en los ejemplos de la Entrega 9 (página 4 del PDF)
 * para trabajar y testear el frontend antes de integrar el backend final.
 */
export const DATOS_PRUEBA_SUBCATEGORIAS: Categoria[] = [
  {
    id: "cat-alim-mercado",
    nombre: "Mercado",
    tipo: "gasto",
    padreId: "cat-alim",
    nombrePadre: "Alimentación",
    archivada: false,
  },
  {
    id: "cat-alim-restaurantes",
    nombre: "Restaurantes",
    tipo: "gasto",
    padreId: "cat-alim",
    nombrePadre: "Alimentación",
    archivada: false,
  },
  {
    id: "cat-alim-delivery",
    nombre: "Delivery",
    tipo: "gasto",
    padreId: "cat-alim",
    nombrePadre: "Alimentación",
    archivada: false,
  },
  {
    id: "cat-trans-gasolina",
    nombre: "Gasolina",
    tipo: "gasto",
    padreId: "cat-trans",
    nombrePadre: "Transporte",
    archivada: false,
  },
  {
    id: "cat-trans-taxi",
    nombre: "Taxi",
    tipo: "gasto",
    padreId: "cat-trans",
    nombrePadre: "Transporte",
    archivada: false,
  },
];

export const DATOS_PRUEBA_HISTORIAL: MovimientoHistorialSugerencia[] = [
  {
    nota: "Mercado del sábado",
    categoriaValor: "Alimentación › Mercado",
    categoriaEtiqueta: "Alimentación › Mercado",
    fecha: "2026-11-03",
    orden: 1,
  },
  {
    nota: "Gasolina bomba Las Mercedes",
    categoriaValor: "Transporte › Gasolina",
    categoriaEtiqueta: "Transporte › Gasolina",
    fecha: "2026-11-08",
    orden: 2,
  },
  {
    nota: "Pizza con amigos",
    categoriaValor: "Alimentación › Restaurantes",
    categoriaEtiqueta: "Alimentación › Restaurantes",
    fecha: "2026-11-10",
    orden: 3,
  },
];
