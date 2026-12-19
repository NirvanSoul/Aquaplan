# Arquitectura técnica
v0.1 · Propuesta implementable, no código.

## Stack y forma
React/TypeScript/Vite (PWA) + API Rust Axum/Tokio + SQLx + PostgreSQL local. Monolito modular: evitar microservicios prematuros. Workers de importación/forecast/optimización en proceso separado o cola persistente cuando lo justifique la carga. No obligar a usuarios a instalar software. HTTPS corporativo en producción, localhost para desarrollo. Docker Compose propuesto si el entorno/licencia de runtime lo permite. Sin proveedor externo obligatorio.

```mermaid
flowchart TD
  A[PWA: gestores, coordinación, planificación] --> B[API HTTPS Rust]
  B --> C[Auth y autorización por ámbito]
  B --> D[Servicios de dominio]
  D --> E[(PostgreSQL)]
  D --> F[Cola jobs persistente]
  F --> G[Worker: import forecast optimize]
  G --> E
  G --> H[Adaptadores Excel Power BI meteorología]
```

## Límites de módulos
Organization, Workforce, Scheduling, Operations, SelfService/Requests, Capacity, Forecast, Optimizer, Analytics, Integrations, Administration, Audit/Notifications. Un módulo controla operaciones de su dominio; no duplicar reglas. Transporte HTTP → casos de uso → dominio → repositorios/adaptadores; evitar capas vacías. Backend dueño de invariantes, contrato API tipado/validado (OpenAPI candidato) y DTO no exponen filas internas directamente. Compartir identificadores/contratos, no depender de UI.

## API orientativa
- GET /api/v1/organization, /employees, /schedules?period&scope&version; paginación/filtrado por servidor y ámbito.
- POST /imports (staging), GET /imports/:id, POST /imports/:id/commit.
- POST /schedule-versions; PATCH /assignments/:id con revision/If-Match; POST /schedule-versions/:id/publish.
- POST /operational-events; GET /capacity?unit&day&version.
- POST /swaps; POST /swaps/:id/accept|reject|cancel|approve. Idempotencia y autorización.
- POST /forecast-runs, /simulation-runs, /optimization-runs; GET /jobs/:id. 202 y progreso real; cancelación si implementada. Resultados no publicados.
- GET /me, /notifications. No endpoints de credenciales corporativas inventados.
Errores estructurados: código, mensaje útil, campos inválidos, correlation_id; 409 para revisión obsoleta; 403/404 según política de no divulgación. No incluir trazas/secretos al usuario.

## Actualización y concurrencia
Polling moderado inicialmente (por pantalla/visibilidad), invalidación de caché al escribir; SSE después si la necesidad está medida y autorizado, reconexión y último estado. Evitar una petición por celda. Agregar requerimientos/horarios en endpoints por rango y scope. Consultas de lectura no bloquean optimizador. No procesar solicitudes en memoria como única fuente. Persistir estado de job, timeout, cancelación, idempotencia, resultado, errores. Capacidad de diseño 900 empleados; 900 x 40 = 36.000 pares por día en franja de 15 min, no equivale a 36.000 lecturas HTTP. No construir solver mensual monolítico sin benchmark; segmentar por unidades compatibles y coordinar recursos compartidos.

## PWA y despliegue
Manifest, iconos propios, service worker para shell y assets versionados; evitar almacenar respuestas sensibles en Cache Storage/IndexedDB por defecto. Mutaciones requieren conexión; mostrar offline y último refresco sin presentar datos antiguos como actuales. Actualización disponible: avisar y evitar pérdida de formularios. Compatibilidad Chrome/Edge; móvil según autorización. Acceso local solo loopback por defecto; no abrir puertos a Internet. Base de datos local separada por env; secretos .env local ignorado (ejemplo sin credenciales), backups y migraciones. Hosting futuro validado por IT, SSO posible Entra ID (no confirmado), TLS, cookies seguras y autorización servidor. No simular una integración como si fuera real.

## Estructura inicial candidata
frontend/, backend/, migrations/, tests/, docs/, .agents/skills/. Mantener archivo corporativo fuera de repositorio incluso si está en .gitignore. Tests/fixtures solo sintéticos. No incluir binarios, credenciales, logs ni exports sensibles. Dependencias fijadas por lockfile, CI con formato/lint/tests/licencias. Usar adaptadores manuales antes que integración no autorizada.
