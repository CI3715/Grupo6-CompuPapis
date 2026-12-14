# Registro de deuda técnica — Cuentas Claras (`v1.2.0`)

Siguiendo la sección 3 de la Guía Técnica (máximo una partida por integrante, documentando ubicación, justificación, impacto, plan de resolución en horas y condición de disparo), se registran las cuatro partidas de deuda técnica pendientes al cierre de la versión **`v1.2.0`**, en coherencia con la sección 6 del [Informe final](informe-final.pdf). Las antiguas partidas `D-001` (módulo heredado `entrega7_local.rs` y sus pruebas) y `D-003` (vistas paralelas de informe de gastos con `app/app/informe-gastos.tsx`) quedaron resueltas antes de `v1.2.0`.

## D-001 · Verificación en máquina limpia, actualización in-place y flujo E2E contra Neon en instaladores publicados

- **Ubicación:** [docs/entrega-10-verificacion.md](entrega-10-verificacion.md) (sección 3) y artefactos `.msi`, `.deb`, `.AppImage` y `.apk` generados por `.github/workflows/release.yml`
- **Justificación:** GitHub Actions generó, firmó y publicó automáticamente los cuatro instaladores y `SHA256SUMS.txt` en el [Release `v1.2.0`](https://github.com/CI3715/Grupo6-CompuPapis/releases/tag/v1.2.0) (14 de diciembre de 2026), pero el registro de ejecución manual en equipos limpios sin herramientas de desarrollo (`RNF-12`) y la prueba de registro/inicio de sesión contra Neon desde los binarios publicados siguen pendientes de documentarse en la tabla de verificación.
- **Impacto:** Diferencias específicas de cada sistema operativo de destino (SmartScreen/WebView2 en Windows, dependencias gráficas en Linux/AppImage o permisos en Android) podrían pasar inadvertidas sin ejecutar el protocolo en máquinas limpias.
- **Plan de resolución:** Descargar los artefactos del Release `v1.2.0`, verificar `SHA256SUMS.txt`, ejecutar instalación limpia, actualización sobre versión anterior y sincronización grupal contra Render/Neon en cada plataforma, y completar la tabla de resultados (**estimación: 4 h**).
- **Condición de disparo:** Antes de la demostración final de la Entrega 10.

## D-002 · Versión mínima de Node.js (`>= 22.6`) no fijada en `app/package.json` (`engines`) ni en `.nvmrc`

- **Ubicación:** `app/package.json` y raíz del repositorio (`.nvmrc`)
- **Justificación:** `npm test` usa `--experimental-strip-types`, pero no se restringió el entorno local para agilizar la configuración inicial.
- **Impacto:** En entornos con Node `< 22.6`, `npm test` falla al ejecutar pruebas con sintaxis TypeScript.
- **Plan de resolución:** Declarar `"engines": { "node": ">=22.6.0" }` en `app/package.json` y añadir `.nvmrc` en la raíz (**estimación: 1 h**).
- **Condición de disparo:** Cuando algún integrante o colaborador no pueda ejecutar `npm test` localmente.

## D-003 · Separación hexagonal pendiente en contextos restantes del servidor

- **Ubicación:** `server/src/` (contextos de autenticación, amistades y administración de grupos; ver [ADR 033](adr/033-fronteras-backend.md))
- **Justificación:** En la reorganización de `v1.2.0` se separaron los adaptadores HTTP y PostgreSQL de gastos grupales y cambios incrementales, pero se difirió reorganizar los demás contextos del servidor para no tocar todo el arranque simultáneamente antes del cierre.
- **Impacto:** Los contextos pendientes mantienen acoplamiento parcial entre casos de uso y adaptadores, dificultando aislar pruebas unitarias sin PostgreSQL.
- **Plan de resolución:** Extraer puertos y casos de uso de autenticación, amistades y grupos hacia la capa de aplicación del servidor y desacoplar la coordinación transaccional de resoluciones en SQLite (**estimación: 5 h**).
- **Condición de disparo:** Antes de incorporar nuevos endpoints o contextos en el servidor (`v1.3.0`).

## D-004 · Cobertura parcial de interacciones del frontend y flujos de cobro/liquidación

- **Estado actual:** La suite ya incluye pruebas de componentes reales con Testing Library y Vitest en `app/tests/componentes/`. Sigue pendiente ampliar la cobertura de flujos completos en Tauri/dispositivos y completar los flujos de solicitudes de cobro y liquidaciones con confirmación (`ESC-07`).
- **Ubicación:** `app/tests/componentes/`, `app/tests/` y [diagrama de solicitud de cobro](c4/04-secuencias.md)
- **Justificación:** Se priorizó la cobertura del núcleo Rust (`dominio` y `aplicacion`) y de las funciones puras en `app/lib` por restricciones de tiempo.
- **Impacto:** Las interacciones sin prueba y las diferencias visuales entre WebViews requieren verificación manual adicional.
- **Plan de resolución:** Ampliar la suite existente sobre pantallas y flujos todavía sin pruebas (**estimación: 6 h**).
- **Condición de disparo:** Antes de incorporar nuevas pantallas o rediseños de interfaz.
