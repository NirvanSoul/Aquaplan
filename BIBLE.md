# AquaPlan — Biblia del proyecto
**v0.1 · 18 de diciembre de 2026 · Especificación funcional y técnica inicial**
Proyecto interno propuesto para Customer Experience (CEX) de AquaService. Autor de la iniciativa: Alan. Documento de trabajo para personas y agentes de desarrollo. No es autorización de despliegue, tratamiento externo de datos ni política laboral aprobada.

## 0. Lectura rápida
AquaPlan es una PWA de Workforce Management (WFM) para centralizar la planificación de CEX, organizar la plantilla y su jerarquía, registrar incidencias, medir disponibilidad efectiva por franja, prever llamadas y recomendar asignaciones de recursos. El producto debe ayudar a Bea (planificación/conducción) y coordinación; Ana, subdirectora de Operaciones CEX, ha priorizado el proyecto y concedido tiempo remunerado de desarrollo. AquaCall queda en segundo plano. Entregar incrementos observables y medibles semanalmente, dentro de la jornada asignada; capacidad semanal aún no confirmada.

**La primera meta es una herramienta local funcional de planificación y conducción; no un optimizador autónomo ni una integración productiva.** La arquitectura permitirá un futuro acceso web compartido. Excel deja de ser la fuente de verdad de AquaPlan una vez importado y validado; se conserva como entrada/salida y como sistema oficial durante pruebas paralelas si Operaciones así lo establece. PostgreSQL local será el almacenamiento relacional inicial. Toda publicación futura requiere aprobación.

### Decisiones y status
- CONFIRMADO: información comunicada por Alan; pendiente de ratificación formal donde proceda.
- DECISIÓN: dirección de diseño elegida en la conversación, no aprobación corporativa.
- PROPUESTA: candidato que necesita validación técnica o empresarial.
- PENDIENTE: información no disponible; no asumir silenciosamente.

| ID | Estado | Definición |
|---|---|---|
| C01 | CONFIRMADO | AquaPlan prioritario; Ana concede tiempo pagado, sin cambio contractual anunciado. |
| C02 | CONFIRMADO | Bea gestiona horarios, bajas, permisos, personas fuera del servicio, modalidad, colores y comunicaciones manualmente; consulta Power BI para analizar demanda. |
| C03 | CONFIRMADO | Existen archivos de horarios de una organización de diciembre descartada y datos de horarios y llamadas de 2025 y 2026 de uso de prueba/no operativo. No se han examinado sus bytes ni su estructura en este trabajo. No confundir organización descartada con asistencia real. |
| C04 | CONFIRMADO | Franja operativa habitual de departamentos 08:30–18:30; métricas de llamadas cada 30 min: 20 bloques. |
| C05 | CONFIRMADO | Gestores de 6 h: descanso de 15 min, generalmente flexible. Gestores de 8 h: almuerzo de 60 min dentro de 8 h, asignado por necesidades operativas; las 2 h de otros canales se sitúan al final de las primeras 6 h. No es turno partido. |
| C06 | CONFIRMADO | Supervisores: jornada de 8 h; niveles superiores también tienen horario y parámetros particulares/editables. |
| C07 | CONFIRMADO | Departamentos citados: ATC España, ATC Portugal, Cobros, Retiradas y Abonos (nombre exacto a verificar). Nuevos departamentos sin cambios de código. Pocos empleados son polivalentes entre departamentos; sí existe movilidad entre canales, según competencias. |
| C08 | CONFIRMADO | Método actual: comparación con el mismo día del año anterior y ajuste por crecimiento de cartera. Budget = volumen esperado de llamadas; significado exacto de Peso y cálculo de necesidad pendientes. |
| C09 | CONFIRMADO | Ana quiere investigar clima y verificar si aporta precisión. No se conoce efecto ni signo. |
| C10 | CONFIRMADO | PWA accesible con enlace, sin instalación obligatoria. Chrome y Edge como objetivo. |
| C11 | DECISIÓN | React + TS + Vite PWA; backend Rust/Axum; PostgreSQL local; arquitectura modular y portable. |
| C12 | DECISIÓN | Identidad mínima: azul cielo, marino, aguamarina; alertas amarillas, errores rojos. Motion suave, no ornamental. |
| C13 | PROPUESTA | Autoservicio: intercambio bilateral de turnos, validación determinista y aprobación automática solo si autorizada. |
| C14 | PROPUESTA | Capacidad de diseño hasta 900 empleados y 200–900 solicitudes/accesos diarios como hipótesis por aclarar; no es cifra verificada ni pico simultáneo. |
| C15 | PENDIENTE | Alojamiento y SSO corporativos, permisos Power BI, horas disponibles, políticas de RH y reglas de publicación. |

## 1. Problema y objetivos
La planificación actual combina Excel, Power BI y correo. Bea calcula demanda y cobertura, actualiza incidencias y cambios de turno y distribuye información a coordinación. La dispersión crea trabajo repetitivo, dificultad para identificar déficit por franja y riesgo de versiones discordantes. AquaPlan debe:
1. Representar la estructura operativa configurable de CEX, incluidos puestos superiores.
2. Centralizar turnos y actividades, distinguir horas de presencia, contrato, canal y disponibilidad real.
3. Mostrar cobertura por unidad, canal, franja, día y equipo; actualizaciones reflejadas en una fuente común.
4. Reducir cambios manuales mediante autoservicio y validación de intercambios.
5. Replicar primero el método de previsión actual y comparar mejoras con históricos válidos.
6. Simular alternativas antes de publicarlas; evidenciar déficits irresolubles.
7. Medir impacto, fiabilidad y ahorro sin inventar beneficios.

## 2. Alcance y evolución
**Fase A:** entorno local reproducible, perfilado/importación, organigrama, catálogos, empleados, equipos, contratos, horarios, actividades y versiones; exportación y vista amigable.
**Fase B:** conducción operativa, ausencias, modalidad, supervisión, calendario individual, solicitudes, notificaciones, permisos simulados/locales y auditoría; cobertura manual/estimada cuando parámetros disponibles.
**Fase C:** históricos 2025–2026, carga de expectativas de llamadas manual/CSV, Budget y peso confirmados, meteorología, backtesting y diagnóstico de necesidades.
**Fase D:** optimización con restricciones, simulación histórica y piloto en paralelo para 2027, integraciones y controles corporativos. No se necesita ML para los primeros entregables. Puede priorizarse un flujo de autoservicio o diagnóstico si Ana lo decide.
Fuera del MVP: nómina, fichaje oficial, datos médicos, evaluación de productividad individual, CRM, grabación/auditoría de llamadas, reemplazo de Talkdesk o Power BI, aplicaciones nativas, publicación autónoma, optimización de todos los canales sin métricas.

## 3. Actores
- Dirección/subdirección: visibilidad global y seguimiento; permisos concretos a acordar.
- Planificación (Bea): gestionar borradores, incidencias, diagnóstico, simulaciones, publicación si autorizada.
- Coordinación/supervisión: consultar equipo propio, horarios y disponibilidad; registrar cambios según alcance.
- Gestores: calendario propio, solicitudes e intercambio de turnos. No acceso indiscriminado a horarios personales.
- Administración/IT/RH: configuración autorizada, identidades, reglas, seguridad y despliegue. Cargos laborales y permisos de software son independientes.
- Agentes de desarrollo: entornos y datos aprobados, fixtures sintéticos; no acceso por defecto a datos personales.

## 4. Requisitos funcionales (registro central)
P0 = columna vertebral local; P1 = piloto funcional; P2 = expansión. No equivale a sprint ya aprobado.

| ID | Prioridad | Requisito y aceptación mínima |
|---|---|---|
| ORG-01 | P0 | Crear/editar/archivar unidades y jerarquía sin código; impedir ciclos y conservar historial. |
| ORG-02 | P0 | Asociar equipos, responsables, cargos y competencias con vigencia; consultar organización a fecha. |
| WF-01 | P0 | Ficha empleado con identificador estable, contrato, unidad, equipo, supervisor y actividades autorizadas. |
| WF-02 | P0 | Configurar políticas por unidad/puesto/contrato/persona con fechas y restricciones obligatorias. |
| IMP-01 | P0 | Importar Excel a staging: vista previa, mapa columnas/códigos/colores, duplicados, errores y trazabilidad. |
| IMP-02 | P0 | Reimportación idempotente; ningún error sobreescribe datos sin confirmación. Exportar horario validado. |
| SCH-01 | P0 | Editor día/semana/mes filtrable; turnos con inicio/fin, modalidad, actividades y descansos. |
| SCH-02 | P0 | Borradores y versiones, copia y edición colectiva validada, publicación separada y reversión trazable. |
| SCH-03 | P0 | Soportar horarios de supervisores y áreas superiores sin obligar previsión telefónica. |
| OPS-01 | P1 | Registrar ausencias, permisos, formación, teletrabajo, fuera del servicio y reincorporación sin borrar plan. |
| OPS-02 | P1 | Conducción: planificado vs disponible, detalle de franjas, alertas, historial y filtros. |
| CAP-01 | P1 | Calcular disponibilidad prevista por solapamiento temporal y competencia sin doble conteo. |
| CAP-02 | P1 | Comparar capacidad y necesidad por bloque; déficit y excedente, mostrar datos faltantes explícitamente. |
| SELF-01 | P1 | Mi horario, calendario individual, solicitudes y estados con permisos. |
| SWAP-01 | P1 | Dos usuarios consienten intercambio específico; revalidación servidor, aceptación atómica y auditoría. |
| SWAP-02 | P1 | Reglas de supervisión, caducidad, cancelación, rechazo, conflictos y aprobación si autorizada. |
| NOT-01 | P1 | Notificaciones internas; email corporativo solo tras autorización y con entrega verificable. |
| DEM-01 | P1 | Importar histórico y expectativas por bloque; reproducir Budget y peso tras definición formal. |
| DEM-02 | P2 | Integrar climatología/forecast, evaluar versiones con/sin clima y controlar horizonte. |
| SIM-01 | P1 | Simular datos históricos y alternativos sin modificar horarios publicados; reproducibilidad. |
| OPT-01 | P2 | Proponer plan viable con reglas duras, objetivos ponderados y explicación de déficit. |
| AUTH-01 | P0 | Identidades locales exclusivamente de desarrollo, permisos por rol/ámbito, API valida cada petición. |
| AUD-01 | P0 | Registrar cambios relevantes, actor, fecha, objeto, antes/después minimizados, motivo y versión. |
| UI-01 | P0 | Interfaz sobria, responsive, navegación clara, tablas virtualizables, motion reducido y PWA. |
| INT-01 | P2 | Integraciones Microsoft/Power BI y clima detrás de adaptadores; manual si no hay permiso. |
| QA-01 | P0 | Pruebas y documentación por sprint; no presentar funcionalidades incompletas como entregadas. |

## 5. Tiempo y disponibilidad
La demanda se expresa por 20 bloques [08:30,09:00), ..., [18:00,18:30) bajo calendario de servicio configurable. Almacenamiento preciso en minutos/timestamps; optimización de 15 min propuesta para descansos, sin impedir otros horarios. Guardar zona IANA por unidad/sede, instantes UTC y fecha local de planificación; Portugal puede diferir en hora local. Confirmar si CEX usa siempre hora peninsular española para informes.

Jornada laboral no equivale a disponibilidad en llamadas. Los de 8 h tienen 1 h de almuerzo incluida y 2 h de otros canales al final. Una plantilla posible de 08:30 a 16:30 sería 08:30–11:30 llamadas, 11:30–12:30 almuerzo, 12:30–14:30 llamadas, 14:30–16:30 email: 5 h netas de llamadas + 2 h otras + 1 descanso. Es una interpretación aritmética que debe confirmar Bea (ubicación exacta del almuerzo y tratamiento de descansos). Para 6 h, si los 15 min están dentro y asignación única a llamadas, 5 h 45 min netas. No asumir que todas las jornadas son iguales ni que los supervisores atienden llamadas.
Ver [reglas de negocio](docs/BUSINESS_RULES.md).

## 6. Datos e integraciones
Archivos 2025/2026 y organización de diciembre descartada: preservar procedencia, versión, naturaleza (borrador/plan/real), fecha de extracción, unidad, granularidad y calidad. Validar reconciliación con totales y no mezclar datos sintéticos con corporativos. Si falta información, usar escenarios sintéticos identificados.
Power BI: export manual Excel/CSV primero, conexión futura con API/semántica/fuente original según IT. Meteorología: AEMET, archivos meteorológicos horarios y previsiones históricas (licencia y disponibilidad por revisar), ponderación geográfica por cartera agregada, no por ubicación del contact center sin justificación.
Ver [modelo de datos](docs/DATA_MODEL.md) y [motor predictivo](docs/FORECAST_CAPACITY.md).

## 7. Arquitectura y seguridad
PWA React/TS/Vite, API Rust/Axum/Tokio + SQLx, PostgreSQL local; organización modular simple. Jobs pesados fuera de request web. Integraciones encapsuladas, futura infraestructura corporativa sin acoplamiento a proveedor. Service worker solo caché segura de shell estático; datos sensibles no en caché abierta, mutaciones online, estados de conexión claros. Demo local y piloto empresarial son entornos distintos.
Identidad corporativa futura (Entra ID si aprobada), mínimo privilegio y ámbito jerárquico, transacciones, auditoría, secretos externos al repo, backups y separación de datos. No exportar datos reales ni ejecutar agentes externos sin permiso. Modelo y estrategia: [arquitectura](docs/ARCHITECTURE.md), [seguridad y QA](docs/SECURITY_QA.md).

## 8. UX y reutilización
Prioridad: leer mucha información cómodamente, mantener orientación y reducir clics. Interfaz blanca/gris claro, marino, cielo, aguamarina y estados semánticos. Navegación compacta, tablas virtualizadas, encabezados fijos, filtros/leyenda, vistas día/semana/mes, paneles de detalle y autoservicio móvil si autorizado. Sin glassmorphism, degradados ni tarjetas ornamentales. Motion de 100–250 ms habitual, no bloquear acciones, respetar reducción de movimiento. Ver [diseño](docs/DESIGN_SYSTEM.md) y [motion](docs/MOTION_GUIDELINES.md).
Reutilizar TanStack Table/Virtual, dnd-kit, shadcn/ui, ECharts y bibliotecas Rust para Excel; otras piezas evaluables. No copiar un producto completo ni instalar todas las alternativas. Licencias y pruebas de adopción en [dependencias](docs/DEPENDENCIES.md).

## 9. Validación y medición
Comparar 2025→2026 con corte temporal y datos conocidos a la fecha de decisión; 2027 en modo paralelo antes de uso real. Comparar baseline actual, modelo sin clima y modelo con clima; WAPE, MAE, sesgo por bloque y día; no afirmar causalidad. Capacidad: horas-agente, déficit y exceso separados; no contar personas dos veces. Ahorro: minutos por tarea antes/después, volumen real, incidencias y adopción. No usar previsión ajustada con datos futuros como resultado real ni inferir nivel de servicio alternativo sin simulación válida.
Ver [ROADMAP.md](ROADMAP.md) y [criterios de QA](docs/SECURITY_QA.md).

## 10. Pendientes críticos (no bloquear prototipo con datos ficticios)
- Q01 Archivo real: hojas, IDs, estados, colores, tipos de dato y si horarios son planificados/realizados. Qué acceso y tratamiento autoriza IT.
- Q02 ¿Qué representa Peso? ¿Cómo se calcula Budget, crecimiento, necesidad, nivel de servicio, AHT y ausencias? ¿Llamadas por departamento/cola y tipología?
- Q03 ¿Almuerzo siempre dentro del tramo inicial de 6 h? ¿Cómo se imputa el descanso flexible de 15 min? ¿Descansos de supervisor y modalidades?
- Q04 ¿Días de apertura, festivos, horarios especiales, Portugal y zonas horarias? ¿Jornada de responsables superiores?
- Q05 ¿Reglas de cambio, antelación, aprobación, congelación, competencias, cambios colectivos, horas extra y excepciones?
- Q06 ¿Qué puestos tienen acceso a qué ámbitos y qué roles pueden publicar, cambiar reglas o acceder a datos de ausencia?
- Q07 ¿Volumen de empleados vs solicitudes por día, concurrencia real? ¿Acceso móvil y fuera de red permitido?
- Q08 ¿Distribución agregada clientes por zona y evolución temporal? ¿Históricos de presupuestos, AHT, servicio, abandono y categoría?
- Q09 ¿Horas remuneradas semanales asignadas, recursos, responsables y fechas? ¿IT y RH validan seguridad/despliegue?
- Q10 ¿Colores/branding oficial, significado de separación y catálogo de estados, nomenclatura oficial de Abonos?
- Q11 ¿Mínimo de supervisores, movilidad autorizada y cobertura otros canales?
- Q12 ¿Política laboral efectiva y derechos de descansos, límites y retención, aprobada por responsables?
Registrar resoluciones en [DECISIONS.md](DECISIONS.md). No inventar respuestas.
