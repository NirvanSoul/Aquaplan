# Seguridad, calidad y aceptación
v0.1 · Requisitos de ingeniería, no certificación ni dictamen de cumplimiento.

## Datos y entornos
Desarrollo local con fixtures sintéticos por defecto. Los históricos/Excel corporativos solo en entorno autorizado por AquaService y con tratamiento acordado (acceso, almacenamiento, retención, backups, exportación y eliminación). Base de prueba separada de futura producción. Datos personales aunque planificación descartada; no Git, no agentes externos, no subir a SaaS, no exportar por defecto. No diagnósticos médicos. IDs seudonimizados para análisis si autorizado; minimizar incluso logs y capturas. No ejecutar macros. Límites tamaño/filas y contenido de import, protección frente a zip bombs, fórmulas exportadas como texto si origen no confiable y sanitización. No mostrar PII en error.
SSO Entra ID candidato, autenticar y verificar token/issuer/audience si aprobado. Local: identidades demo separadas, sin credenciales reales, no mecanismo demo habilitado en producción. RBAC+scope servidor en lectura/escritura/export; excluir datos de otros equipos; no confiar en IDs de URL. TLS, CSP, CSRF según auth, cookies seguras y sesiones revocables, límite de peticiones, validación inputs, SQL parametrizado, protección XSS/inyección, gestión secretos, dependencias auditadas. Auditoría append-only lógica y acceso a logs restringido. No prometer RGPD hasta revisión corporativa. Alojamiento no decidido; acceso fuera red y móviles sujeto a IT.

## Criterios de pruebas
| ID | Tipo | Caso mínimo |
|---|---|---|
| T01 | Unidad | 20 bloques exactos, límites semiabiertos, hora local y cambio horario |
| T02 | Unidad | 15 min flexibles y 60 min de almuerzo; no doble descuento de ausencias |
| T03 | Unidad | Supervisor no suma capacidad telefónica sin asignación explícita |
| T04 | Integración | Jerarquía sin ciclos, archivar preserva histórico |
| T05 | Integración | Cambios contrato/supervisor con vigencia, sin reescribir pasado |
| T06 | Import | Reimportación idéntica no duplica; fila inválida informa error, sin convertir null a cero |
| T07 | Import/export | Reconciliar totales, leyenda y versiones en fixture |
| T08 | Integración | Borrador, publicación permitida, escenario y reversión conservan historia |
| T09 | Concurrencia | Solicitudes simultáneas sobre mismo turno, doble clic, idempotencia, cobertura compartida |
| T10 | Concurrencia | Baja y versión obsoleta invalidan swap, rollback de ambos cambios |
| T11 | Autorización | Negar acceso fuera de ámbito y mutaciones no autorizadas incluso por API directa |
| T12 | E2E | Dos cuentas demo solicitan/aceptan, revisión o aplicación según política; histórico |
| T13 | Unidad | Budget/peso y redondeo, WAPE con cero, no uso de datos posteriores al corte |
| T14 | E2E | Cambio de incidencias recalcula cobertura, distingue plan/real/estimado |
| T15 | UX | Chrome/Edge, tamaño de monitor, 200/900 filas, teclado, focus, contrastes, motion reducido |
| T16 | PWA | Shell offline, datos sensibles sin cache, operaciones online, actualización no pierde edición |
| T17 | Jobs | Timeout/cancelación, error con estado recuperable, no modifica publicado |
| T18 | Operación | Backup/restauración local, migraciones y datos consistentes |
| T19 | Seguridad | Licencias/fuentes/vulnerabilidades y secretos, no macros ni PII en logs |
| T20 | Optimización | Escenario sin solución, mostrar holgura y reglas, no publicar automáticamente |

Propuesta de benchmark: fixture 900 empleados, consultas de calendario semanal con volumen representativo, 200–900 solicitudes diarias como escenario (número a confirmar); ráfagas 10/30/50 usuarios concurrentes sintéticos, medir p50/p95, error rate, CPU/memoria y DB; probar carreras sobre mismas filas y ámbitos. Objetivo de desarrollo orientativo p95 lecturas <500 ms en hardware documentado y 0 inconsistencias, no SLA de producción; registrar condiciones y revisar con IT. Solver/import jobs medidos aparte; tiempo no garantizado. No probar carga en sistemas reales sin permiso.

## Definition of done por sprint
Requisito ID y criterio aceptados; implementación revisada; tests unitarios/integración/E2E relevantes ejecutados con resultados; demo con fixture o datos autorizados; no errores críticos conocidos; seguridad/licencias verificada para cambios; migración/rollback si corresponde; docs y decisiones actualizadas; lista de riesgos/pendientes; usuario valida incremento. Registrar horas reales, no inventar resultados. Si falta autorización, entregar prototipo local y marcar bloqueado lo productivo.

## Piloto
Shadow mode: comparar 2027 con planificación oficial sin cambiarla; validar diferencias y métricas. Aprobación Operaciones, IT y RH según responsabilidades; plan de rollback, backup, propietarios, soporte, monitorización y respuesta incidentes. Acceso gradual (Bea → coordinación piloto → gestores autorizados). Parar ante errores de permisos, horarios o cobertura. No enviar notificaciones reales desde demo.
