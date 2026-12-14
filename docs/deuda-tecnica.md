# Registro de deuda técnica — Cuentas Claras (`v1.1.1`)

Siguiendo la sección 3 de la Guía Técnica (máximo una partida por integrante, documentando ubicación, justificación, impacto, plan de resolución en horas y condición de disparo), se registran las cuatro partidas de deuda técnica aceptadas al cierre de la versión **`v1.1.1`**, en coherencia con la sección 6 del [Informe final](informe-final.pdf).

## D-001 · Módulo heredado duplicado de gastos de grupo

- **Ubicación:** `entrega7_local` en `app/src-tauri/src/infraestructura/sqlite/entrega7_local.rs`
- **Justificación:** Se conservó temporalmente tras migrar al esquema definitivo de sincronización grupal para evitar regresiones en pruebas previas.
- **Impacto:** Aumenta la superficie de mantenimiento y puede confundir sobre qué funciones de persistencia grupal están activas.
- **Plan de resolución:** Eliminar `entrega7_local`, sus tablas asociadas y actualizar las pruebas que aún lo referencien (**estimación: 3 h**).
- **Condición de disparo:** Antes de iniciar la siguiente versión funcional (`v1.2.0`).

## D-002 · Versión mínima de Node.js (`>= 22.6`) no fijada en `app/package.json` (`engines`) ni en `.nvmrc`

- **Ubicación:** `app/package.json` y raíz del repositorio (`.nvmrc`)
- **Justificación:** `npm test` usa `--experimental-strip-types`, pero no se restringió el entorno local para agilizar la configuración inicial.
- **Impacto:** En entornos con Node `< 22.6`, `npm test` falla al ejecutar pruebas con sintaxis TypeScript.
- **Plan de resolución:** Declarar `"engines": { "node": ">=22.6.0" }` en `app/package.json` y añadir `.nvmrc` en la raíz (**estimación: 1 h**).
- **Condición de disparo:** Cuando algún integrante o colaborador no pueda ejecutar `npm test` localmente.

## D-003 · Vistas paralelas de informe de gastos por categoría

- **Ubicación:** `app/app/informe-gastos.tsx` (Entrega 9) y `app/app/informeGastos.tsx` en `app/app/informes.tsx` (Entrega 10)
- **Justificación:** Se mantuvo la vista de E9 junto con la nueva pestaña de Informes de E10 para no alterar flujos de presupuestos antes del cierre.
- **Impacto:** Duplica lógica de presentación y mantiene dos rutas visuales para consultar gastos por categoría.
- **Plan de resolución:** Unificar ambas vistas dentro de `informes.tsx` conectada a los comandos de informe del núcleo y retirar `informe-gastos.tsx` (**estimación: 4 h**).
- **Condición de disparo:** Antes de la publicación de la versión `v1.2.0`.

## D-004 · Cobertura parcial de interacciones del frontend

- **Estado actual:** La suite ya incluye pruebas de componentes reales con Testing Library y Vitest. Sigue pendiente ampliar la cobertura de flujos completos en Tauri y dispositivos.
- **Ubicación:** `app/tests/componentes/` y `app/tests/`
- **Justificación:** Se priorizó la cobertura del núcleo Rust (`dominio` y `aplicacion`) y de las funciones puras en `app/lib` por restricciones de tiempo.
- **Impacto:** Las interacciones sin prueba y las diferencias visuales entre WebViews requieren verificación adicional.
- **Plan de resolución:** Ampliar la suite existente sobre pantallas y flujos todavía sin pruebas (**estimación: 6 h**).
- **Condición de disparo:** Antes de incorporar nuevas pantallas o rediseños de interfaz.
