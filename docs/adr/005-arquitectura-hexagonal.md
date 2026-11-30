# ADR 005 - Arquitectura hexagonal

## Estado

Aceptada como dirección arquitectónica. La separación por capas debe seguir verificándose en cada módulo; este ADR no certifica conformidad completa.

## Contexto

La guía técnica del proyecto exige separar las reglas de negocio de detalles externos como bases de datos, red e interfaz.

## Decisión

El sistema seguirá una arquitectura hexagonal basada en dominio, aplicación, puertos, adaptadores e infraestructura.

## Alternativas consideradas

- Arquitectura organizada únicamente por tecnología.
- Acceso directo desde la lógica de negocio a infraestructura.

## Consecuencias

Las dependencias deben apuntar hacia las capas internas.

La infraestructura implementará puertos definidos por la aplicación y no será conocida por el dominio.

## Estado de implementación

El libro local tiene un crate `app/crates/dominio` con reglas y puertos de repositorio, reloj e identificadores. Su manifiesto no incluye Tauri, SQLite ni clientes de red. El crate `app/crates/aplicacion` contiene los casos de uso de monedas y tasas y depende del dominio; `app/src-tauri` implementa los adaptadores y conserva módulos de compatibilidad para sus comandos. Un adaptador falso permite probar el dominio con reloj e identificadores controlados.

En el servidor, autenticación define un puerto de repositorio de identidad, operaciones de aplicación genéricas y un adaptador PostgreSQL separado. Un repositorio falso comprueba las operaciones de identidad sin base de datos; las pruebas del servidor están en `server/src/pruebas/servidor.rs`.

La separación es parcial: todavía hay casos de uso en el crate de dominio y en el adaptador Tauri, el archivo principal del dominio debe dividirse por responsabilidades y los puertos de tiempo e identificadores están asociados al repositorio. La autenticación aún conserva validación y criptografía junto a sus rutas HTTP. Amistades, grupos, gastos y sincronización del servidor requieren puertos propios, capas de aplicación y pruebas con adaptadores falsos; las rutas restantes de `server/src/main.rs` necesitan dividirse. Estas tareas siguen la dirección de esta decisión, pero no se consideran completadas aquí.

Para inspeccionar las dependencias directas desde la raíz:

```sh
cargo tree --manifest-path app/src-tauri/Cargo.toml -p cuentas-claras-dominio --depth 1
cargo tree --manifest-path app/src-tauri/Cargo.toml -p cuentas-claras-aplicacion --depth 1
```
