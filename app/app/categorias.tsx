"use client";

export default function PantallaCategorias() {
  return (
    <main className="page-view">
      <section className="hero-card" aria-label="Resumen de categorías">
        <div className="hero-top">
          <div>
            <span className="hero-eyebrow">Cuentas Claras • Local-First</span>
            <h1 className="hero-title">Categorías</h1>
            <p className="hero-subtitle">
              Organiza tus gastos e ingresos en categorías y subcategorías.
            </p>
          </div>
        </div>
      </section>

      <div className="empty-state">
        <p className="empty-title">Pantalla en construcción</p>
        <p className="empty-description">
          Aquí aparecerá la lista de categorías y subcategorías.
        </p>
      </div>
    </main>
  );
}