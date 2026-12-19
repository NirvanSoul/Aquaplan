# AquaPlan — Sprint 0: Auditoría documental y preparación técnica

**Fecha:** 2026-12-18 · **Estado:** PROPUESTA para revisión de Alan · **Alcance:** solo lectura de la documentación y del entorno local, sin implementación.

> Este documento no modifica la documentación normativa: BIBLE, AGENTS, ROADMAP, DECISIONS y `docs/` siguen igual. Las mejoras que propone son **propuestas** y cada una necesita una entrada aprobada en `DECISIONS.md`. No se ha instalado nada, no se ha inicializado ningún proyecto ni base de datos y no se ha consultado ningún servicio externo. Las afirmaciones sobre licencias y librerías se basan en lo que declara `docs/DEPENDENCIES.md` y en conocimiento general. **Hay que verificarlas en la versión exacta cuando se instale cada pieza.**

---

## 1. Resumen ejecutivo

La documentación es **sólida, prudente y casi siempre coherente**. Separa bien lo confirmado de lo pendiente, prohíbe inventar reglas y elige una arquitectura proporcionada: un monolito modular con Rust/Axum, PostgreSQL y una SPA/PWA en React. **El volumen de datos no es un problema.** 900 empleados y dos años de histórico por bloques de 30 minutos caben con holgura en un único PostgreSQL. La complejidad real está en tres sitios: las **reglas de negocio todavía sin confirmar**, la **visualización densa** de la rejilla y la **consistencia de versiones e intercambios**.

Conclusiones principales:

1. **El Sprint 1 puede empezar con datos sintéticos.** No depende de ninguna regla de negocio pendiente si se limita a la plataforma, la organización configurable, la identidad de demostración, la autorización por ámbito y la auditoría.
2. **El bloqueo real para empezar es el entorno, no el negocio.** En este equipo no hay PostgreSQL, Docker ni Podman, el proyecto no es un repositorio Git y pnpm está roto. Hace falta autorización para instalar PostgreSQL nativo e inicializar Git.
3. **Hay un riesgo crítico de producto que no bloquea el Sprint 1.** Sin una decisión de alojamiento (ADR-010/C15), ninguna funcionalidad llega a Bea ni a los gestores. Una instalación "local" escuchando solo en loopback y "sin instalación en equipos CEX" deja la aplicación únicamente en el equipo de desarrollo. El autoservicio y los intercambios (SELF/SWAP) no aportan valor real hasta que exista ese alojamiento, y conviene empezar ya la conversación con IT.
4. **Hay una incoherencia en la regla de 8 h.** C05, el ejemplo de BIBLE §5 y BR-03 no coinciden. Afecta al cálculo de capacidad (I05) y debe resolverse antes de CAP-01.
5. **Faltan piezas que la documentación menciona.** No existe `.agents/skills/` y el catálogo de dependencias omite piezas imprescindibles: gestión del estado del servidor en el frontend, enrutador, Tailwind/Radix (que shadcn/ui arrastra implícitamente), generación del contrato API y librerías de fecha y hora.
6. **Conviene adelantar AUTH-01 y AUD-01 al Sprint 1.** Ambos son P0, pero el ROADMAP sitúa los permisos en I04. Añadir autorización y auditoría a posteriori es caro y arriesgado.

**Recomendación:** el proyecto está **preparado para iniciar el Sprint 1, con condiciones** (ver §10). Son tres autorizaciones de entorno, unos minutos de decisión, no bloqueos de negocio.

---

## 2. Comprensión del proyecto

| Aspecto | Comprensión |
|---|---|
| Problema | Bea planifica Customer Experience con Excel, Power BI y correo, lo que produce trabajo repetitivo, versiones que no coinciden y poca visibilidad de los déficits por franja (BIBLE §1). |
| Producto | PWA interna de Workforce Management (WFM): organización configurable, horarios versionados, ausencias y conducción, capacidad frente a necesidad en 20 bloques de 30 min, autoservicio y, más adelante, previsión y optimización. |
| Primera meta | Herramienta **local** de planificación y conducción. **No** es un optimizador autónomo ni una integración productiva (BIBLE §0). |
| Usuarios | Planificación (Bea), coordinación y supervisión, gestores, dirección e IT/RH. El cargo y el permiso de software son conceptos separados. |
| Fases | A: base de datos y horarios → B: conducción y autoservicio → C: datos, Budget y clima → D: optimización y piloto 2027. |
| Fuente de verdad | PostgreSQL para AquaPlan. Excel se mantiene como entrada y salida, y como sistema oficial durante las pruebas en paralelo (ADR-008). |
| Stack | React + TS + Vite (PWA), Rust/Axum/Tokio/SQLx y PostgreSQL. Sin proveedor cloud obligatorio. |
| Restricciones | Sin datos reales en Git ni en agentes externos, sin datos médicos, sin publicación automática y sin IA si basta una solución determinista. |

**Estado de la información** (según BIBLE §0, DECISIONS y BUSINESS_RULES):

- **CONFIRMADO:** C01–C10. La franja 08:30–18:30 en 20 bloques; jornadas de 6 h y 8 h con sus descansos; los supervisores trabajan 8 h; los departamentos citados; el método actual de "mismo día del año anterior × crecimiento"; el interés por el clima; Chrome y Edge sin instalación.
- **DECISIÓN DE PROYECTO:** C11 (stack), C12 (identidad mínima) y ADR-001/002/003/004/006/008/009.
- **PROPUESTA:** C13 (intercambios con aprobación automática), C14 (900 empleados y 200–900 solicitudes), ADR-005 (precisión de minutos, rejilla de 15 min, métricas de 30 min), ADR-007 (solver), ADR-012 (catálogo de dependencias) y todas las reglas BR marcadas PROP.
- **PENDIENTE:** C15, ADR-010, ADR-011 y Q01–Q12.

---

## 3. Evaluación de la documentación y la arquitectura

### 3.1 Documentación

**Fortalezas.** Etiqueta el estado de cada afirmación, define requisitos con identificador y criterio mínimo (BIBLE §4), propone pruebas concretas T01–T20, fija una Definition of Done y aplica una disciplina estricta sobre datos y licencias. La jerarquía documental está clara.

**Debilidades.**
- La redacción está muy comprimida. Algunas frases son ambiguas por elipsis, como C05, C14 o "bloquear ámbitos de cobertura", y un agente puede interpretarlas de varias formas.
- Algunas referencias no existen: `.agents/skills/`, citado en README y en ARCHITECTURE §Estructura.
- El ROADMAP mezcla en I01 tareas que se pueden hacer ya con otras que dependen de autorización (el inventario de archivos reales).
- Ningún documento recoge un mapa de dependencias explícito entre las preguntas Q y los incrementos I. Se propone uno en §7.2.

### 3.2 Arquitectura y responsabilidades

| Tema | Valoración | Comentario |
|---|---|---|
| Monolito modular | ✅ Correcto | Proporcional a 900 usuarios y una persona desarrollando. Evita microservicios. |
| Lista de módulos (12) | ⚠️ Demasiado granular al inicio | Bien como mapa conceptual, pero no hay que crear 12 módulos vacíos. Basta con materializar cada módulo cuando llegue su sprint (ARCHITECTURE ya pide "evitar capas vacías"). |
| Capas HTTP → casos de uso → dominio → repositorios | ✅ con matiz | Recomiendo un **núcleo de dominio puro** (intervalos, vigencias, reglas) en un crate sin E/S, muy probado, y SQL directo con SQLx en los módulos sin una abstracción de repositorio genérica. |
| Cola de jobs persistente y worker | ✅ diferido | No hace falta hasta la importación pesada, la previsión o la optimización. Cuando haga falta, una tabla `jobs` en PostgreSQL con `FOR UPDATE SKIP LOCKED` en el mismo binario, sin Redis ni broker. |
| Polling antes que SSE | ✅ Correcto | 900 usuarios consultando cada 30–60 s son 15–30 peticiones por segundo: carga trivial para Axum si los endpoints se limitan por ámbito y rango. |
| Contrato API "OpenAPI candidato" | ⚠️ Concretar | Para el trabajo multiagente conviene que el contrato **se genere desde Rust** (utoipa) y que los tipos TS se generen a partir de él. Si no, la API y la UI se desincronizan. |
| Frontend servido por… | ⚠️ No definido | Propuesta: en producción y en la demo, **Axum sirve el build estático** con el mismo origen. Así no hay CORS, las cookies son simples y queda un único artefacto desplegable, lo que facilita la futura decisión de alojamiento. En desarrollo, el proxy de Vite. |
| Autenticación | ⚠️ No definida en la forma | Propuesta: **sesión de servidor con cookie** HttpOnly, Secure en producción y SameSite=Strict, guardada en PostgreSQL (patrón BFF). El navegador no guarda tokens. Encaja con "no cachear datos sensibles" y con un futuro OIDC de Entra ID en el servidor. |
| Docker Compose | ⚠️ Riesgo de licencia | Docker Desktop exige suscripción de pago a empresas grandes (verificar las condiciones vigentes y la política de AquaService). No hay runtime de contenedores en el equipo. Propuesta: **PostgreSQL nativo** para desarrollo y contenedores opcionales, nunca obligatorios. |

### 3.3 Modelo de datos relacional

**Correcto:** UUID internos; IDs externos únicos por origen; nombres que no actúan como identidad; UTC más zona IANA más fecha local; vigencias; descanso modelado como actividad; distinción entre 0 y null; staging de importación con checksum; auditoría con datos minimizados.

**A mejorar:**

1. **Hay redundancias entre `unit_memberships`, `team_memberships` y `team_supervisors`.** Si el equipo pertenece a una unidad, la unidad del empleado se deriva de su equipo. Propuesta:
   - `team_memberships(employee_id, team_id, membership_role, valid_during)`, donde el supervisor es un rol de la membresía;
   - `unit_authorizations` solo para la movilidad entre unidades autorizada (BR-05).

   Así hay una sola fuente por relación, como la propia DATA_MODEL pide.
2. **Los nombres `employment_roles` y `roles` se confunden** (cargo frente a permiso). Propuesta: `job_positions` para el cargo laboral y `access_roles` para el permiso. Refuerza la regla "cargo ≠ permiso".
3. **Vigencias:** usar `daterange` o `tstzrange` con semántica semiabierta `[)` y restricciones `EXCLUDE USING gist` (extensión `btree_gist`, contrib incluida en PostgreSQL) para impedir solapes en el propio motor: contratos, membresías principales y asignaciones de una misma versión. Es más fiable que validarlo solo en la aplicación.
4. **Una jerarquía temporal sin ciclos no es trivial.** Con `parent_id` y vigencia, el árbol debe ser acíclico **en cada fecha**. Propuesta:
   - `org_units` guarda la identidad y `org_unit_links(unit_id, parent_id, valid_during)` las relaciones, con EXCLUDE por unidad;
   - la comprobación de ciclo se hace con un CTE recursivo para el intervalo afectado;
   - las escrituras se serializan con un `pg_advisory_xact_lock` global, aceptable porque estas escrituras son raras.
5. **No hay que hacer bitemporalidad completa.** El tiempo de validez solo es necesario donde la historia importa: organización, contratos, membresías, competencias y políticas. El tiempo de registro se cubre con `audit_logs` y `operational_events`. Evita un modelo bitemporal generalizado, que sería sobreingeniería.
6. **Falta el modelo de versión publicada (decisión necesaria antes de I03).** Los documentos combinan `schedule_versions` (snapshots), `row_revision` y "publicado se cambia con nueva revisión/evento". Siguen sin respuesta:
   - si un intercambio o una ausencia modifica la versión publicada o crea una nueva;
   - cómo se aplica de forma atómica un intercambio entre empleados de **unidades con versiones distintas**.

   Propuesta, a decidir en el Sprint 2:
   - **plan vigente** mutable solo mediante *change sets* auditados, con revisión por fila y registro append-only;
   - `schedule_versions` como snapshots inmutables para borrador, escenario y línea base publicada;
   - versionado por **periodo** (por ejemplo, semana y ámbito) en lugar de por unidad, para que un intercambio entre unidades sea una sola transacción.
7. **Texto libre y riesgo de datos médicos.** `absences.status` y los "motivos" con texto libre invitan a escribir diagnósticos. Propuesta: categorías codificadas, texto libre opcional, corto y con aviso, y permiso específico para "ver ausencia" (ya previsto).
8. **Generación de UUID.** `gen_random_uuid()` es nativo desde PostgreSQL 13, así que no hace falta pgcrypto. Si se instala PostgreSQL 18, `uuidv7()` nativo ofrece IDs ordenables que favorecen los índices. Hay que verificarlo en la versión instalada.

### 3.4 Escalabilidad (hasta 900 empleados)

Estimación de órdenes de magnitud, no medida:

| Dato | Volumen aproximado | Conclusión |
|---|---|---|
| Turnos | 900 × ~22 días ≈ 20.000/mes | Trivial para PostgreSQL |
| Actividades | ~4–5 por turno ≈ 80–100.000/mes, ~1–1,2 M/año (más los snapshots) | Bajo con índices `(employee_id, rango)` y `(version_id, fecha)` |
| Histórico de llamadas | 730 días × 20 bloques × N colas (por ejemplo, 10) ≈ 146.000 filas | **SQL basta; Polars no está justificado** |
| Meteorología horaria | 8.760 h × zonas × años | Pequeño |
| Semana de 900 en la UI | ~6.300 turnos y ~30.000 segmentos; 2–3 MB de JSON sin comprimir, unos cientos de KB con gzip | Viable. Mejor con DTO compacto y filtrado por ámbito y unidad |
| Vista diaria de 15 min | 900 × 40 = 36.000 celdas | **Virtualizar filas y columnas es obligatorio**; sin hacerlo, el DOM no lo soporta |

**El cuello de botella probable es el render del frontend, no la base de datos.** Por eso el spike de la rejilla debe ir en el Sprint 1.

### 3.5 Concurrencia e intercambios

El diseño de BUSINESS_RULES es correcto: consentimiento vinculado a la versión, revalidación en el servidor, transacción atómica, bloqueo en orden estable o aislamiento SERIALIZABLE, outbox e idempotencia. Hay que concretar algunos puntos:

- "Bloquear el ámbito de cobertura" no tiene un mecanismo definido. Propuesta: `pg_advisory_xact_lock` sobre claves `(unidad, fecha_local)` **ordenadas**, seguido de `SELECT … FOR UPDATE` sobre las asignaciones (también ordenadas por id), y después la comprobación de `row_revision` y de las reglas. Es determinista, sin interbloqueos por el orden, y más predecible que SERIALIZABLE con reintentos.
- Hay que distinguir dos cosas. **Pueden convivir varias solicitudes pendientes** sobre un mismo turno. Al **aplicar** una, las demás quedan invalidadas por la revisión. Es preferible a impedirlas con un índice único, que bloquea al usuario sin necesidad.
- **Edición colectiva** (SCH-02): un lote con revisiones por fila debe ser todo o nada y devolver un 409 con la lista de filas en conflicto.
- Las reglas de intercambio dependen de Q05. El motor puede construirse con reglas tipadas y configurables, pero **la aprobación automática requiere autorización** (C13).

### 3.6 Seguridad, privacidad y tratamiento de datos

**Correcto:** fixtures sintéticos, ausencia de datos médicos, macros nunca ejecutadas, protección frente a zip bombs y fórmulas, RBAC con ámbito en el servidor, 403/404 sin divulgación, secretos fuera del repositorio y auditoría append-only.

**Propuestas:**
- **Roles de base de datos separados:** `aquaplan_migrator` (DDL) y `aquaplan_app` (DML), con `REVOKE UPDATE, DELETE ON audit_logs FROM aquaplan_app`. Hace que "append-only" lo garantice el motor y no solo el código.
- **Identidad de demostración segura:**
  - el acceso por selector de usuario, sin contraseña, solo existe con `APP_ENV=development` y `DEMO_AUTH=true`;
  - el binario **se niega a arrancar** si detecta la identidad de demostración en otro entorno;
  - así no se guardan contraseñas ni se gestiona ninguna credencial.
- **Logs sin PII:** registrar IDs y `correlation_id`, nunca nombres; un filtro en `tracing`.
- **RLS (Row Level Security)** de PostgreSQL: **no** al inicio. Primero autorización en la aplicación, con las pruebas T11 obligatorias. RLS queda como defensa en profundidad para cuando haya acceso analítico directo (Power BI).
- **CSRF:** SameSite=Strict más la exigencia de una cabecera personalizada en las mutaciones.

### 3.7 Viabilidad de la arquitectura PWA

- C10 ("accesible con enlace, sin instalación") **ya se cumple con una SPA normal**. El service worker aporta poco al principio: un shell offline y la opción de instalarla. En cambio, introduce riesgos conocidos: bundles obsoletos y caché confusa en desarrollo.
- **Propuesta:** el Sprint 1 entrega una SPA sin service worker. El manifiesto y el service worker (vite-plugin-pwa, en modo `prompt` para actualizar y con `NetworkOnly` para `/api/*`) llegan en el sprint del piloto local (I11) o antes si Operaciones lo pide. T16 sigue siendo válida en ese momento.
- La viabilidad móvil y fuera de la red depende de IT (Q07) y del alojamiento: no es un problema técnico.

### 3.8 Predicción, dimensionamiento y optimización

**Correcto y riguroso:** replicar primero el método de Bea, backtesting temporal sin fuga, métricas WAPE, MAE y sesgo bien definidas, el clima como hipótesis con resultado negativo documentable, la separación entre ETP medio y personas en un instante concreto, y no compensar déficit con excedente.

**Riesgos y propuestas:**
- I06 está **bloqueado por Q02** (significado de Peso, Budget y necesidad). Sin Q02 solo se puede cargar la expectativa manual o por CSV y mostrar "necesidad no calculable". Está bien previsto.
- **Pronósticos meteorológicos archivados:** para evaluar el clima *ex ante* hacen falta previsiones emitidas antes de la fecha de corte. Hay que verificar la cobertura temporal real de AEMET y del archivo de ejecuciones de Open-Meteo. **La API alojada y gratuita de Open-Meteo es para uso no comercial**, y un uso corporativo interno probablemente requiere plan de pago, autoalojamiento o AEMET. Hay que decidirlo antes de I08.
- **Augurs** es experimental según su propio upstream y **Python** añadiría un segundo runtime. Propuesta: las líneas base en Rust o SQL; Python, si acaso, solo en análisis exploratorio fuera del producto.
- **Optimización (I10, 24–40 h) es la estimación más optimista del ROADMAP.** Un MILP con reglas laborales reales, competencias y descansos suele requerir varias iteraciones. Propuesta:
  1. primero un **diagnóstico de déficit y simulación "qué pasaría si"** (SIM-01), que aporta el 80 % del valor;
  2. el solver solo cuando Q02, Q03, Q05 y Q12 estén resueltos;
  3. HiGHS se compila con C++/CMake, así que conviene aislarlo en su propio crate para no penalizar la compilación del resto.

### 3.9 Frontend y visualización de grandes volúmenes

- **La rejilla de horarios no es una tabla:** es una línea de tiempo bidimensional con segmentos posicionados por hora. Propuesta:
  - TanStack Virtual como núcleo de la rejilla (filas × días o franjas), con un componente propio;
  - TanStack Table para las pantallas tabulares: empleados, errores de importación, auditoría.
  - Usar TanStack Table *dentro* de la rejilla añade complejidad sin beneficio claro, y el spike lo confirmará.
- **Faltan dependencias imprescindibles en el catálogo:** estado del servidor y caché (TanStack Query), que cubre el polling por visibilidad y la invalidación descritos en ARCHITECTURE; enrutador; tipos generados de la API; fecha y hora con zona IANA; y test runner, lint y formato.
- **Fecha y hora en el navegador:** evaluar la API `Temporal` nativa en las versiones de Chrome y Edge corporativas. Si no está disponible, usar una librería con soporte IANA. No calcular bloques en el cliente: **el servidor devuelve los bloques ya resueltos** y el cliente solo los presenta.
- **Estructura por *features*** (organización, plantilla, horarios…) con `shared/ui` y `shared/api`, en lugar de carpetas por tipo técnico. Facilita repartir el trabajo entre agentes.

### 3.10 Sistema de diseño y motion

**Contraste calculado** con WCAG 2.x sobre los tokens candidatos:

| Token | Sobre blanco | Sobre `bg` #F5F7FA | Implicación |
|---|---:|---:|---|
| primary #173B5B | 11,58 | 10,79 | ✅ Texto y fondo con texto blanco |
| muted #64748B | 4,76 | **4,43** | ⚠️ No llega a 4,5 sobre `bg`: oscurecer ligeramente o usarlo solo sobre `surface` |
| danger #DC2626 | 4,83 | 4,50 | ⚠️ En el límite sobre `bg` |
| success #16805B | 4,91 | 4,58 | ✅ por poco |
| warning #D97706 | **3,19** | **2,97** | ❌ No sirve para texto normal; solo como icono o fondo con texto oscuro |
| sky #69BCE8 | **2,11** | **1,96** | ❌ No llega a 3:1 ni siquiera como indicador gráfico (WCAG 1.4.11); el texto blanco sobre sky también falla (2,11) |
| aqua #30BFB9 | **2,26** | **2,11** | ❌ Igual que sky; primary sobre aqua da 5,12 y sí cumple |
| border #DCE5EC | 1,28 | 1,19 | ⚠️ Válido como separador decorativo; **no** para bordes de inputs, que necesitan 3:1 |

Propuestas:
- Definir **dos variantes por acento**: una de *relleno* (sky o aqua con texto `primary`) y una *fuerte* para trazos e indicadores (variantes más oscuras que lleguen a 3:1).
- Añadir un `border-strong` para los controles.
- Usar 14 px como base, con un modo compacto opcional de 13 px. 13 px como valor por defecto es agresivo en monitores de 1366×768.
- C12 dice "alertas amarillas", pero el token es ámbar o naranja. No es grave, pero hay que alinear el vocabulario (Q10).

**Motion:** las pautas son excelentes y sobrias. Detalles:
- el token `slow=300ms` no cubre la fila "Gráfica 250–350 ms";
- la librería Motion probablemente **no hace falta nunca**, porque CSS y View Transitions con alternativa cubren todos los casos descritos.

### 3.11 Librerías y skills reutilizables

- **No existe `.agents/skills/`.** README dice que el paquete incluye "skills borradores locales originales", pero no están en el repositorio. Hay que aclarar si se perdieron al extraer el paquete o si están pendientes (P-01).
- **Skills externas** (DEPENDENCIES §Skills externas): ninguna aporta algo imprescindible al Sprint 1.
  - *Supabase Postgres Best Practices* puede servir como lectura de referencia sin instalarla.
  - *Vercel React Best Practices* es en buena parte específica de Next.js y su licencia tiene una incidencia abierta.
  - *Playwright* (OpenAI) es innecesaria: Playwright se usa directamente.
  - Recomendación: **no adoptar ninguna en el Sprint 1.**

### 3.12 Dependencias entre funcionalidades y sprints

```
I01 Entorno ─► I02 Organización/plantilla ─► I03 Editor ─► I04 Versiones/publicación ─► I05 Conducción ─► I06 Necesidades
   │               │ (Q01 para Excel real)     │ (decisión modelo versión)               │ (ADR-011/Q03)    │ (Q02)
   │               └──────────────────────────────────────────────────────────────────► I07 Autoservicio/swaps (Q05, Q06 + ALOJAMIENTO)
   └─ AUTH/AUD (adelantar) ──► todas las mutaciones
I08 Históricos/clima (Q01, Q08, licencia de datos meteorológicos) ─► I09 Backtesting ─► I10 Optimización (Q02, Q03, Q05, Q12)
I12 Integraciones/despliegue (C15/ADR-010) ─► uso real por cualquier persona distinta del desarrollador
```

---

## 4. Problemas encontrados, clasificados por severidad

**Leyenda.** 🔴 Crítico · 🟠 Importante · 🟢 Opcional. **Bloquea S1** = impide empezar el Sprint 1.

### 🔴 Críticos

| ID | Hallazgo | Evidencia | Bloquea S1 | Momento de resolución |
|---|---|---|---|---|
| K-01 | **El entorno local no es reproducible hoy.** No hay PostgreSQL, Docker ni Podman; el proyecto no es un repositorio Git; pnpm está roto (falta su ejecutable interno). Sí hay Rust 1.97, Node 24.18, npm 11.16 y git 2.54. | Inspección del equipo (`command -v`) | **Sí** | Antes del S1: autorizar la instalación de PostgreSQL nativo y `git init` |
| K-02 | **Sin decisión de alojamiento, ninguna funcionalidad llega a Operaciones.** "Local, solo loopback" más "sin instalación en equipos CEX" significa que solo el equipo de desarrollo puede usarla. SELF-01 y SWAP-01 (para gestores) no aportan valor real sin servidor compartido y SSO. | BIBLE §0, §7; ARCHITECTURE §PWA; C15; ADR-010 | No | Iniciar ya la conversación con IT. Es un plazo de espera largo y no cuenta como desarrollo (ROADMAP) |
| K-03 | **[RESUELTO EN PARTE 2026-12-18, ADR-013: el almuerzo no es retribuido; 8 h de trabajo + 1 h de almuerzo; queda por confirmar la ventana del almuerzo]** **La regla de las 8 h es incoherente.** C05 sitúa las 2 h de otros canales "al final de las primeras 6 h"; el ejemplo de §5 las sitúa en las horas 7–8 (14:30–16:30); BR-03 habla de "2 h finales". Son lecturas incompatibles que cambian la capacidad telefónica por bloque. | BIBLE C05 y §5; BUSINESS_RULES BR-03; ADR-011 | No | Antes de I05 (CAP-01). Si el modelo guarda actividades explícitas y no las deriva, el editor (I03) no queda bloqueado |
| K-04 | **No hay autorización para datos reales (Q01).** IMP-01, IMP-02, I08 e I09 dependen de ella, y I01 la incluye como si fuera inmediata. | ROADMAP I01; BIBLE C03, Q01; SECURITY_QA | No (el S1 es sintético) | Antes de I02 con Excel real. Mientras tanto, perfilado de un fixture que imite la estructura (cuando se conozca) |

### 🟠 Importantes

| ID | Hallazgo | Propuesta | Bloquea S1 |
|---|---|---|---|
| H-01 | **[RESUELTO 2026-12-18: restaurada desde el paquete original `AquaPlan_Bible_v0.1.zip`; Finder no mostraba la carpeta oculta]** Falta `.agents/skills/`, aunque README y ARCHITECTURE la citan | Aclarar su origen (P-01). Mientras tanto, AGENTS.md es suficiente | No |
| H-02 | AUTH-01 y AUD-01 son P0, pero los permisos están en I04 | Esqueleto de autorización por ámbito y auditoría transaccional en el S1 | No (es una decisión de alcance) |
| H-03 | El catálogo de dependencias omite piezas necesarias: TanStack Query, enrutador, Tailwind/Radix (implícitos en shadcn/ui), utoipa y openapi-typescript, fecha y hora (chrono/chrono-tz o jiff), Vitest, ESLint/Prettier o Biome, y axe-core (**MPL-2.0**, requiere revisión según la propia política) | Lista de §6, con verificación de la licencia al instalar | Sí, en parte (hay que aprobar la lista) |
| H-04 | Testcontainers necesita un runtime de contenedores (no lo hay) y Docker Desktop tiene condiciones de licencia corporativa | `sqlx::test` (una base de datos efímera por test sobre PostgreSQL nativo) | No |
| H-05 | sky, aqua y warning no cumplen el contraste; muted en el límite | Variantes "fuertes", `border-strong` y verificación automática con axe | No |
| H-06 | Redundancias y nombres confusos en el modelo de datos (§3.3, puntos 1–2) | Simplificar antes de la primera migración de plantilla | No (se resuelve en el S1) |
| H-07 | La jerarquía temporal sin ciclos no tiene diseño | `org_unit_links` con vigencia, CTE recursivo y lock (§3.3, punto 4) | No (se resuelve en el S1) |
| H-08 | El modelo de versión y plan publicado no está decidido (§3.3, punto 6) | ADR en el S2, antes del esquema de horarios | No |
| H-09 | Excel: los colores tienen significado (C02) y calamine está orientado a valores (soporte de estilos limitado). Los **formatos condicionales** obligan a evaluar reglas para conocer el color efectivo | Spike en I02 con un archivo autorizado y umya-spreadsheet. Si hay formato condicional, mapear la regla, no el color | No |
| H-10 | La capacidad semanal (Q09) es desconocida y algunas estimaciones son optimistas (I03 20–32 h para una rejilla editable virtualizada con validación; I10 24–40 h) | Reestimar tras el S1 con horas reales | No |
| H-11 | El texto libre en ausencias puede acabar conteniendo diagnósticos | Categorías codificadas, texto libre limitado y con aviso | No |
| H-12 | Licencia y uso de los datos meteorológicos (Open-Meteo gratuito = no comercial) y disponibilidad de pronósticos archivados | Decidir el proveedor antes de I08 | No |
| H-13 | Mecanismo de bloqueo de cobertura sin especificar | Advisory locks ordenados (§3.5) | No |
| H-14 | C14 es ambiguo: "200–900 solicitudes/accesos diarios" puede referirse a intercambios o a peticiones HTTP | Aclarar (P-09). No afecta a la arquitectura, que soporta ambas lecturas | No |
| H-15 | El ROADMAP sitúa el fixture de 900 en I03, pero lo necesita el spike de la rejilla del S1 | Generador sintético en el S1 | No |

### 🟢 Opcionales

| ID | Hallazgo / mejora |
|---|---|
| O-01 | Diferir el service worker; una SPA cumple C10 (§3.7). |
| O-02 | Los tokens de motion no cubren las gráficas (250–350 ms). La librería Motion probablemente no hará falta. |
| O-03 | Fuente base de 14 px con modo compacto. |
| O-04 | Jobs con PostgreSQL y `SKIP LOCKED` cuando hagan falta, sin infraestructura adicional. |
| O-05 | `migrations/` dentro de `backend/` (convención de SQLx) en lugar de en la raíz. |
| O-06 | Alinear "alertas amarillas" (C12) con el token ámbar. |
| O-07 | RLS como defensa en profundidad cuando haya acceso analítico directo. |
| O-08 | Ignorar `.DS_Store` en `.gitignore` (hay uno en la raíz). |
| O-09 | Polars, Augurs, React Flow y React Big Calendar no son necesarios en las fases A–B. |
| O-10 | Mantener Python fuera del producto; como mucho, cuadernos exploratorios con datos autorizados. |

---

## 5. Propuestas de mejora justificadas (para ADR, pendientes de aprobación)

| Propuesta | Justificación | Alternativa descartada |
|---|---|---|
| **P-ADR-A:** PostgreSQL nativo en desarrollo; contenedores opcionales; tests con `sqlx::test` | No hay runtime de contenedores; licencia de Docker Desktop; menos piezas | Docker Compose obligatorio y Testcontainers |
| **P-ADR-B:** Axum sirve el frontend compilado con el mismo origen | Un único artefacto desplegable, sin CORS, cookies simples, neutral respecto al alojamiento | Servidor estático aparte o CDN |
| **P-ADR-C:** sesión de servidor en cookie (BFF); sin tokens en el navegador | Menos superficie XSS; encaja con OIDC en el servidor en el futuro | JWT en localStorage |
| **P-ADR-D:** contrato OpenAPI generado desde Rust (utoipa) y tipos TS generados (openapi-typescript), con el contrato versionado en el repositorio | Una sola fuente del contrato; los agentes de frontend y backend trabajan en paralelo | Tipos escritos a mano en ambos lados |
| **P-ADR-E:** vigencias con rangos `[)` y `EXCLUDE` (btree_gist) | Invariantes garantizados por el motor (BR-06) | Validar solo en la aplicación |
| **P-ADR-F:** jerarquía temporal en `org_unit_links` con verificación de ciclos serializada | ORG-01 y ORG-02 (historial y consulta a fecha) | `parent_id` mutable sin historial |
| **P-ADR-G:** roles de base de datos separados y auditoría sin UPDATE ni DELETE para la aplicación | "Append-only" garantizado por el motor | Solo convención en el código |
| **P-ADR-H:** núcleo de dominio puro en un crate propio (`aquaplan-core`) | La lógica temporal y de capacidad es la de mayor riesgo; probarla sin base de datos es rápido | Lógica repartida en los handlers |
| **P-ADR-I:** service worker diferido | Riesgo sin valor inicial (§3.7) | PWA completa desde el S1 |
| **P-ADR-J:** modelo de plan vigente con *change sets* y snapshots por periodo (decidir en el S2) | Resuelve intercambios entre unidades y la trazabilidad (§3.3, punto 6) | Una versión por unidad, mutable |
| **P-ADR-K:** advisory locks ordenados `(unidad, fecha)` para aplicar intercambios | Determinista, sin interbloqueos y con un coste de reintento bajo | SERIALIZABLE con reintentos genéricos |
| **P-ROADMAP:** dividir I01 en I01a (entorno y plataforma, desbloqueado) e I01b (inventario real, sujeto a Q01); adelantar AUTH/AUD y el fixture de 900 | Evita mezclar trabajo bloqueado con trabajo libre | Mantener I01 tal cual |

---

## 6. Dependencias recomendadas para la fase inicial

> **Ninguna está instalada.** Licencias según lo que declara el upstream o el conocimiento general. **Al instalar** hay que verificar la versión exacta, las dependencias transitivas, las *features* y los avisos, y registrar todo en `THIRD_PARTY_NOTICES.md` siguiendo DEPENDENCIES §Procedimiento.

### 6.1 Sprint 1 (aportan valor inmediato)

**Infraestructura**

| Pieza | Licencia declarada | Uso en el S1 |
|---|---|---|
| PostgreSQL (nativo, versión 17 o 18 a decidir) con contrib `btree_gist` | PostgreSQL License | Base de datos local |
| Git | GPL-2.0 (herramienta, no se distribuye) | Control de versiones |

**Backend (Rust)**

| Crate | Licencia declarada | Uso |
|---|---|---|
| axum, tokio, tower-http | MIT | API, trazas, request-id, compresión y ficheros estáticos |
| sqlx (postgres, runtime tokio, migrate, macros, uuid, fechas) | MIT OR Apache-2.0 | Acceso a datos, migraciones y `sqlx::test` |
| serde, serde_json | MIT OR Apache-2.0 | Serialización |
| uuid | MIT OR Apache-2.0 | Identificadores |
| chrono + chrono-tz **o** jiff (+ jiff-sqlx) | MIT/Apache · MIT/Unlicense | Zona IANA. Decisión D-04 |
| tracing, tracing-subscriber | MIT | Logs estructurados sin PII |
| thiserror (y anyhow solo en binarios) | MIT OR Apache-2.0 | Errores |
| utoipa | MIT OR Apache-2.0 | OpenAPI generado |
| rand / rand_chacha, sha2 | MIT OR Apache-2.0 | Fixtures deterministas y hash de los tokens de sesión |

**Herramientas Rust de desarrollo:** `sqlx-cli` (MIT/Apache) y `cargo-deny` (MIT/Apache).

**Frontend (npm)**

| Paquete | Licencia declarada | Uso |
|---|---|---|
| react, react-dom, typescript, vite, @vitejs/plugin-react | MIT / Apache-2.0 (TS) | Base |
| react-router **o** @tanstack/react-router | MIT | Navegación. Decisión D-05 |
| @tanstack/react-query | MIT | Estado del servidor, polling por visibilidad e invalidación |
| @tanstack/react-table, @tanstack/react-virtual | MIT | Tabla de empleados y spike de la rejilla |
| shadcn/ui (código copiado, solo los componentes necesarios), Tailwind CSS, Radix UI | MIT | Componentes accesibles con tokens propios. Decisión D-06 |
| lucide-react | ISC (verificar) | Iconos |

**Desarrollo del frontend**

| Paquete | Licencia declarada | Uso |
|---|---|---|
| openapi-typescript | MIT | Tipos desde el contrato |
| vitest, @testing-library/react | MIT | Pruebas unitarias de la UI |
| @playwright/test | Apache-2.0 | E2E en Chrome y Edge |
| @axe-core/playwright | **MPL-2.0** | Accesibilidad automática. Uso de desarrollo sin modificar el código, pendiente de revisión |
| ESLint + Prettier **o** Biome | MIT | Calidad del código |

### 6.2 Diferidas, con el momento de adopción

| Pieza | Momento | Motivo |
|---|---|---|
| calamine, umya-spreadsheet, rust_xlsxwriter | S2/I02, con spike sobre el archivo autorizado | Depende de Q01 y de la estructura real |
| dnd-kit | I03 (editor) | Solo cuando haya edición; teclado primero |
| vite-plugin-pwa | I11 o a petición | §3.7 |
| ECharts | I05/I06 | Heatmaps de cobertura y series; bundle grande, importar por módulos |
| React Big Calendar | I07, solo si la vista propia no basta | Una vista "Mi horario" simple puede ser propia |
| good_lp + HiGHS / OR-Tools | I10, tras el benchmark | ADR-007 |
| Augurs | I08/I09, solo si las líneas base simples no bastan | Experimental |
| Polars | Probablemente nunca | Volumen pequeño (§3.4) |
| React Flow | Opcional, tras I02 | El organigrama visual no es imprescindible; basta un árbol |
| Motion | Probablemente nunca | CSS cubre las pautas |
| Testcontainers | Solo si se aprueba un runtime de contenedores | Lo sustituye `sqlx::test` |

---

## 7. Preguntas pendientes

### 7.1 Nuevas (detectadas en esta auditoría)

| ID | Pregunta | Bloquea |
|---|---|---|
| P-01 | ¿Dónde están las skills de `.agents/skills/` que menciona README? ¿Se perdieron o están pendientes? | Nada crítico |
| P-02 | ¿Autorizas instalar PostgreSQL nativo (Homebrew o Postgres.app) en este equipo e inicializar Git en el proyecto? ¿Es un equipo personal o corporativo, con alguna política de software? | **S1** |
| P-03 | C05 frente a §5 y BR-03: ¿las 2 h de otros canales van **después** de las primeras 6 h (horas 7–8) o **dentro** de ellas? | I05 |
| P-04 | Antes del alojamiento, ¿quién usará AquaPlan? ¿Solo demos en el equipo de Alan, o habrá un servidor interno provisional? | Valor de I05–I07 |
| P-05 | ¿Habrá un repositorio remoto (GitHub/Azure DevOps corporativo)? ¿Lo aprueba IT aunque solo contenga código? Afecta a la CI remota | No (CI local en el S1) |
| P-06 | Gestor de paquetes del frontend: ¿npm (funciona) o reparar pnpm? | No (propuesta: npm) |
| P-07 | ¿Los fixtures deben usar nombres genéricos ("Unidad Sintética 1…") o los nombres reales de departamento de C07? | No (propuesta: genéricos, para no confundirlos con datos reales) |
| P-08 | ¿Priorizará Ana el autoservicio o el diagnóstico de cobertura tras I05? (ROADMAP lo permite) | Orden I06/I07 |
| P-09 | C14: ¿"solicitudes" significa intercambios o accesos a la aplicación? ¿Cuál es el pico simultáneo esperado? | Benchmark de I11 |
| P-10 | ¿Qué versiones de Chrome y Edge hay en los equipos CEX y con qué política de actualización? (API Temporal, View Transitions) | No |

### 7.2 Mapa de preguntas existentes (Q01–Q12) → incremento que bloquean

| Pregunta | Bloquea | Mientras tanto |
|---|---|---|
| Q01 archivo real y autorización | I02 (importación real), I08 | Fixtures sintéticos y el pipeline de importación probado con ellos |
| Q02 Peso, Budget, necesidad, AHT | I06, I10 | Expectativa manual o CSV y "no calculable" visible |
| Q03 descansos | I05 (CAP-01), I10 | Actividades explícitas, sin derivarlas |
| Q04 apertura, festivos, Portugal, zonas | I05, I06 | Calendario configurable por unidad |
| Q05 reglas de intercambio | I07 (aprobación automática), I10 | Todo pasa por aprobación manual |
| Q06 matriz de permisos | Piloto real | Matriz demo configurable |
| Q07 volumen, concurrencia, móvil | I11 (objetivos de carga) | Escenarios 10/30/50 |
| Q08 cartera geográfica e históricos | I08, I09 | Proxy documentado y análisis de sensibilidad |
| Q09 horas asignadas | Planificación de fechas | Sprints por alcance con línea de corte |
| Q10 branding y estados | Ajuste visual final | Tokens candidatos |
| Q11 mínimo de supervisores y movilidad | I05, I10 | Configurable |
| Q12 política laboral efectiva | I07, I10 | Sin límites codificados |

---

## 8. Propuesta detallada del Sprint 1

### 8.1 Objetivo

**Un esqueleto vertical local y reproducible:** organización jerárquica configurable con historial, plantilla sintética de hasta 900 personas, identidades de demostración con autorización por ámbito validada en el servidor y auditoría de cada cambio, más una prueba técnica de la rejilla semanal de 900 filas.

**Requisitos de BIBLE:** ORG-01, ORG-02 (parcial), WF-01 (parcial), AUTH-01, AUD-01, UI-01 (parcial, sin service worker) y QA-01.
**ROADMAP:** I01a, más la parte organizativa de I02, más el esqueleto de permisos de I04.
**Fuera del S1:** importación de Excel, edición de horarios, capacidad, previsión y PWA offline.

### 8.2 Estructura de monorepositorio propuesta

```
AquaPlan/
├── AGENTS.md  BIBLE.md  ROADMAP.md  DECISIONS.md  README.md  THIRD_PARTY_NOTICES.md
├── SPRINT_00_REVIEW.md
├── docs/                      # normativos existentes (sin cambios)
│   └── sprints/               # informes de sprint (nuevo)
├── .agents/skills/            # pendiente P-01
├── .gitignore  .editorconfig  # excluye .env, *.xlsx, *.csv reales, local-data/, .DS_Store, target/, node_modules/
├── Cargo.toml  Cargo.lock  rust-toolchain.toml  deny.toml      # workspace Rust
├── package.json  package-lock.json                             # workspace npm (frontend)
├── contracts/
│   └── openapi.json           # GENERADO desde el backend y versionado; fuente para el frontend
├── backend/
│   ├── crates/
│   │   ├── core/              # aquaplan-core: dominio puro (IDs, vigencias [), jerarquía, errores); sin E/S
│   │   ├── server/            # aquaplan-server: Axum + SQLx
│   │   │   └── src/{platform/, identity/, audit/, organization/, workforce/}
│   │   └── tools/             # aquaplan-tools: CLI (seed de fixtures, export del contrato)
│   └── migrations/            # SQLx; un único agente propietario por sprint
├── frontend/
│   ├── src/
│   │   ├── app/               # router, providers, layout, guardas de rol
│   │   ├── features/{auth,organization,workforce,audit,schedule-spike}/
│   │   └── shared/{ui/, api/ (cliente + tipos generados), design/ (tokens.css, motion.css), lib/}
│   └── tests/e2e/             # Playwright
└── scripts/
    ├── db-setup.sh            # crea roles y bases locales (dev/test) en el PostgreSQL nativo
    └── check.sh               # fmt, lint, tests, cargo-deny, licencias npm y build
```

Los datos corporativos **nunca** van dentro del repositorio. Propuesta: una ruta fuera, por ejemplo `~/AquaPlanData/`, configurada por variable de entorno.

**Por qué tres crates y no doce:**
- `core` aísla la lógica de mayor riesgo y se prueba en milisegundos;
- `server` organiza los módulos de dominio como carpetas, que es suficiente para el aislamiento;
- `tools` evita que el código de fixtures entre en el binario del servidor;
- `forecast` y `optimizer` se crearán como crates cuando lleguen, para aislar dependencias pesadas como HiGHS.

### 8.3 Tareas ordenadas por dependencia

Las horas son persona-hora con revisión humana, pruebas y documentación incluidas. Son **estimaciones, no compromisos**.

| # | Tarea | Depende de | Horas | Archivos y módulos | Agente |
|---|---|---|---:|---|---|
| S1-00 | **Precondiciones** (Alan): autorizar PostgreSQL y Git, aprobar la lista §6.1 y las decisiones D-01…D-06 | — | 0,5–1 | — | Humano |
| S1-01 | Bootstrap: `git init`, `.gitignore`, `.editorconfig`, workspaces Cargo y npm, `rust-toolchain.toml`, `scripts/db-setup.sh`, `.env.example` sin secretos | S1-00 | 3–4 | raíz, `scripts/` | Integrador |
| S1-02 | Migraciones base: extensión `btree_gist`, roles migrator/app; `org_units`, `org_unit_links`, `teams`; `employees`, `team_memberships`, `job_positions`; `users`, `access_roles`, `user_scopes`, `sessions`; `audit_logs` (sin UPDATE ni DELETE para la aplicación) | S1-01 | 5–7 | `backend/migrations/` | Agente DB (propietario único) |
| S1-03 | `aquaplan-core`: tipos de ID, intervalos y vigencias `[)`, detección de ciclos en la jerarquía temporal, errores de dominio y tests unitarios | S1-01 | 3–4 | `backend/crates/core/` | Agente dominio |
| S1-04 | Plataforma API: configuración, enlace solo loopback, errores estructurados (`code`, `message`, `fields`, `correlation_id`), request-id, tracing sin PII, `/health`, servir estáticos | S1-01 | 3–4 | `server/src/platform/` | Agente backend |
| S1-05 | Identidad demo y autorización: selector de usuario solo con `APP_ENV=development` + `DEMO_AUTH`; arranque denegado en otro entorno; sesiones en PostgreSQL; cookie segura; protección CSRF; comprobación de permiso × ámbito (subárbol a fecha); `/me` | S1-02, S1-04 | 5–7 | `server/src/identity/` | Agente backend |
| S1-06 | Auditoría transaccional: helper que escribe en `audit_logs` dentro de la misma transacción que la mutación; consulta de auditoría limitada por permiso | S1-02, S1-04 | 2–3 | `server/src/audit/` | Agente backend |
| S1-07 | Organización: crear, editar y archivar unidades y equipos; mover con prevención de ciclos (lock y CTE); consulta del árbol a fecha; prohibido borrar lo referenciado | S1-03, S1-05, S1-06 | 6–8 | `server/src/organization/` | Agente backend |
| S1-08 | Plantilla mínima: ficha de empleado (sin datos sensibles), membresías con vigencia y rol de supervisor, listado paginado, filtrado y limitado por ámbito | S1-07 | 4–6 | `server/src/workforce/` | Agente backend |
| S1-09 | Generador de fixtures deterministas (semilla, tamaños 50/200/900, nombres genéricos, jerarquía de 3–4 niveles), comando `aquaplan-tools seed` | S1-02 | 3–4 | `backend/crates/tools/` | Agente DB |
| S1-10 | Contrato: anotaciones utoipa, `aquaplan-tools export-openapi` y tipos TS generados; comprobación de que el contrato versionado coincide con el generado | S1-04 (actualizar tras S1-07 y S1-08) | 2–3 | `contracts/`, `frontend/src/shared/api/` | Agente backend |
| S1-11 | Frontend base: Vite, React y TS, router, TanStack Query, tokens CSS (con las correcciones de contraste), layout con barra lateral plegable, inicio de sesión demo, estados vacío, carga, error y sin conexión, reducción de movimiento | S1-01 (con datos simulados), S1-10 | 6–8 | `frontend/src/app/`, `shared/` | Agente frontend |
| S1-12 | Pantallas: árbol organizativo (navegable por teclado, con selector de fecha), formularios de unidad y equipo con errores junto al campo, tabla virtualizada de empleados con panel de detalle, vista de auditoría | S1-11, S1-07, S1-08 | 6–8 | `features/organization`, `workforce`, `audit` | Agente frontend |
| S1-13 | **Spike** de la rejilla 900 × 7 con datos sintéticos en memoria: virtualización de filas y columnas, encabezados y columna de nombre fijos. Informe con mediciones (render inicial, tareas largas durante el scroll) en 1366×768 y 1920×1080 | S1-11 | 3–5 | `features/schedule-spike` | Agente frontend 2 |
| S1-14 | Calidad: `scripts/check.sh`; `cargo-deny` (licencias, avisos de seguridad, fuentes); inventario de licencias npm; tests de integración con `sqlx::test`; E2E con Playwright más axe | progresivo | 4–6 | `scripts/`, `tests/`, `deny.toml` | Agente QA |
| S1-15 | Cierre: informe de sprint (horas reales, pruebas ejecutadas, riesgos), propuestas de ADR para `DECISIONS.md` (a aprobar), guion de demostración y `THIRD_PARTY_NOTICES` actualizado | todo | 2–3 | `docs/sprints/`, notices | Integrador |
| | **Total** | | **57–81** | | |

**Línea de corte**, si la capacidad semanal no alcanza:
- **Núcleo**, demostrable por sí mismo: S1-00…07, S1-09, S1-11, S1-12 (sin empleados), S1-14 y S1-15. Unas **43–60 h**.
- **Ampliación:** S1-08, S1-10, S1-13 y la tabla de empleados. Unas **14–21 h**.

Si la capacidad es de unas 20 h por semana, el Sprint 1 ocupa 3–4 semanas con una demostración intermedia tras el núcleo de backend, siguiendo la regla del ROADMAP de dividir los bloques que superen la capacidad.

> La estimación supera la de I01 (10–16 h) porque absorbe la organización de I02 y los permisos de I04. Comparada con la suma equivalente del ROADMAP (I01 + ~½ I02 + ~½ I04 ≈ 24–44 h), es más alta. Atribuyo la diferencia a la configuración inicial y a las pruebas de concurrencia y autorización, que el ROADMAP no detalla. Habrá que recalibrar con las horas reales.

### 8.4 Trabajo en paralelo sin conflictos

1. **Fase 0, secuencial (integrador):** S1-01 crea el esqueleto de los tres crates, el workspace npm, los archivos raíz y el borrador del contrato (endpoints y DTO de organización). **Solo el integrador** modifica los archivos compartidos: `Cargo.toml` raíz, `package.json` raíz, `.gitignore` y `scripts/`.
2. **Fase 1, en paralelo:**
   - Agente DB: S1-02 y S1-09. Es el **único propietario de `backend/migrations/`**: las migraciones se numeran secuencialmente y ninguna ya fusionada se modifica.
   - Agente dominio: S1-03.
   - Agente backend: S1-04, S1-05 y S1-06.
   - Agente frontend: S1-11 con simulaciones basadas en el borrador del contrato.
3. **Fase 2, en paralelo:**
   - Agente backend: S1-07, S1-08 y S1-10.
   - Agente frontend: S1-12.
   - Agente frontend 2: S1-13 (carpeta aislada `features/schedule-spike`).
   - Agente QA: S1-14.
4. **Reglas de coordinación:**
   - una rama o *worktree* por tarea;
   - cada agente modifica solo sus directorios;
   - los cambios de contrato solo vía `contracts/` y los aprueba el responsable de backend;
   - el frontend regenera los tipos y no los edita a mano;
   - los conflictos en archivos compartidos se resuelven a través del integrador;
   - ningún agente accede a datos reales.

### 8.5 Pruebas necesarias

| Prueba (SECURITY_QA) | Alcance en el S1 |
|---|---|
| T04 | Jerarquía sin ciclos, también **en fechas futuras y pasadas**; archivar conserva el histórico; prohibido borrar lo referenciado |
| T05 | Cambio de membresía o supervisor con vigencia sin reescribir el pasado; consulta "a fecha" correcta |
| T11 | Acceso fuera de ámbito denegado **llamando directamente a la API** (sin UI); mutación sin permiso denegada; respuesta 403/404 según la política; IDs de URL ajenos rechazados |
| T15 (parcial) | 200 y 900 filas en la tabla de empleados y en el spike; teclado y foco; axe sin infracciones serias; `prefers-reduced-motion` |
| T18 (parcial) | Migraciones desde cero en una base de datos vacía; `pg_dump` y restauración local documentada y probada una vez |
| T19 | `cargo-deny` e inventario de licencias npm sin licencias no revisadas; sin secretos en el repositorio; logs sin nombres |
| Nuevas | Concurrencia: dos movimientos simultáneos que juntos formarían un ciclo → exactamente uno falla. Auditoría: toda mutación produce exactamente una entrada en la misma transacción, y un rollback no deja entrada. Demo-auth: el servidor no arranca con `APP_ENV≠development` y `DEMO_AUTH=true`. El contrato generado coincide con el versionado |
| E2E (Playwright, Chrome y Edge) | Inicio de sesión con 3 roles → árbol visible según el ámbito; crear y mover unidad; intento de ciclo con mensaje claro; consulta de la auditoría |

### 8.6 Riesgos y decisiones del Sprint 1

| Riesgo | Mitigación |
|---|---|
| Una política del equipo impide instalar PostgreSQL | Preguntar (P-02); la alternativa es Postgres.app, que no requiere permisos de administrador del sistema (verificar) |
| La verificación de licencias consume tiempo | Lista cerrada (§6.1); cualquier pieza fuera de la lista requiere aprobación |
| La jerarquía temporal resulta más compleja de lo estimado | Limitar el S1 a mover y archivar con vigencia desde una fecha; sin ediciones retroactivas en mitad de un periodo |
| Ampliación del alcance hacia los horarios | El spike es desechable y no crea esquema de horarios |
| Conflictos entre agentes | Propietario único de migraciones y archivos raíz; contrato generado |
| Se percibe la identidad demo como seguridad real | Banner permanente "Entorno de demostración, datos sintéticos" y bloqueo de arranque |

**Decisiones a tomar antes de empezar**, con valor propuesto si no hay respuesta:

| ID | Decisión | Propuesta |
|---|---|---|
| D-01 | Instalación de PostgreSQL | Nativo, versión 18 si está disponible y estable en el canal elegido; si no, 17 |
| D-02 | Gestor de paquetes | npm |
| D-03 | Nombres de los fixtures | Genéricos |
| D-04 | Fecha y hora en Rust | chrono + chrono-tz, por madurez de su integración con SQLx; jiff como alternativa |
| D-05 | Enrutador | React Router |
| D-06 | Componentes | shadcn/ui + Tailwind con tokens como variables CSS |

### 8.7 Entregable demostrable a Operaciones

Demo de 10–15 minutos con datos sintéticos claramente etiquetados:

1. Entrar como **Planificación**, **Supervisor de Unidad X** y **Gestor**: cada rol ve un ámbito distinto.
2. Crear una unidad nueva y un equipo sin tocar código (ORG-01).
3. Mover una unidad. Intentar un ciclo: se rechaza con un mensaje comprensible.
4. Archivar una unidad: **consultar la organización en una fecha anterior** y verla tal como era (ORG-02).
5. Abrir la tabla de 900 empleados: búsqueda, filtro por equipo, desplazamiento fluido y ficha con supervisor y vigencias.
6. Ver la auditoría: quién cambió qué, cuándo y por qué.
7. *Vista previa técnica:* rejilla semanal de 900 personas (spike), presentada como prototipo de rendimiento y no como funcionalidad.

---

## 9. Criterios de aceptación del Sprint 1 (verificables)

| ID | Criterio | Cómo se verifica |
|---|---|---|
| AC-01 | Desde una copia limpia, con PostgreSQL instalado, `scripts/db-setup.sh`, las migraciones, el seed y el arranque dejan la aplicación funcionando en ≤ 5 comandos documentados | Ejecución en una carpeta limpia; pasos en el README |
| AC-02 | `scripts/check.sh` termina con éxito: formato, lint, tests de Rust y del frontend, cargo-deny, licencias y build | Salida registrada en el informe del sprint |
| AC-03 | El servidor solo escucha en loopback por defecto y no arranca con identidad demo fuera de desarrollo | Test automatizado |
| AC-04 | La API rechaza (403/404) toda lectura o mutación fuera del ámbito del usuario, probada con llamadas HTTP directas para al menos 3 roles × 4 operaciones | Tests de integración T11 |
| AC-05 | Ninguna operación permite crear un ciclo jerárquico en ninguna fecha, tampoco con dos peticiones concurrentes | Tests T04 y de concurrencia |
| AC-06 | La consulta de la organización a una fecha pasada devuelve la estructura vigente en esa fecha tras moverla y archivarla | Test T05 y demostración |
| AC-07 | Cada mutación genera exactamente una entrada de auditoría en su misma transacción (actor, acción, entidad, antes y después minimizados, motivo, `correlation_id`) y ninguna si hay rollback | Tests; además, la aplicación no puede hacer UPDATE ni DELETE sobre `audit_logs` |
| AC-08 | Los errores siguen el formato estructurado y no exponen trazas, SQL ni PII | Tests de contrato de error |
| AC-09 | Tabla de 900 empleados y spike 900 × 7: tiempos medidos y documentados en Chrome y Edge a 1366×768 y 1920×1080. Objetivo orientativo: p95 de la API de listado < 500 ms en el hardware documentado; sin tareas de más de 200 ms durante el desplazamiento | Informe del spike (medición real, no asumida) |
| AC-10 | Sin infracciones axe *serious/critical* en las pantallas del S1; navegación completa por teclado; foco visible; `prefers-reduced-motion` respetado | Playwright + axe; revisión manual |
| AC-11 | El contrato generado (`contracts/openapi.json`) coincide con el versionado y el frontend compila con los tipos generados | Comprobación en `check.sh` |
| AC-12 | El repositorio no contiene datos reales, `.env` ni secretos; `.gitignore` cubre Excel y CSV, `local-data/` y `.DS_Store` | Revisión más búsqueda de patrones |
| AC-13 | `THIRD_PARTY_NOTICES.md` lista las dependencias directas incorporadas con su versión y licencia | Revisión |
| AC-14 | Informe del sprint con horas reales, pruebas ejecutadas y sus resultados, pruebas no ejecutadas, riesgos y siguientes pasos (AGENTS y la Definition of Done) | Documento en `docs/sprints/` |

---

## 10. Recomendación final

**Preparado para iniciar el Sprint 1, con condiciones.** No hay bloqueos de negocio para un Sprint 1 con datos sintéticos.

**Bloqueos reales, a resolver antes de empezar** (estimado: < 1 h de Alan):
1. **P-02 / D-01:** autorización para instalar PostgreSQL nativo e inicializar Git en este proyecto.
2. **Aprobar la lista de dependencias de §6.1.** La licencia exacta de cada versión se verifica al instalarla.
3. **Confirmar el alcance del S1:** adelantar AUTH-01, AUD-01 y el fixture de 900 (H-02, H-15), y las decisiones D-02…D-06 o aceptar los valores propuestos.

**Resolubles durante el desarrollo, que no bloquean el S1:**
- K-03 (regla de 8 h): antes de I05.
- H-08 (modelo de versión publicada): ADR en el S2.
- Q01 (datos reales): antes de importar Excel real.
- P-01 (skills).
- H-12 (proveedor de datos meteorológicos): antes de I08.

**Acción a iniciar ya, en paralelo y fuera del desarrollo:** abrir con IT la conversación sobre alojamiento y SSO (K-02, C15, ADR-010). Es el camino crítico para que AquaPlan llegue a usuarios reales.

---

*Fin del Sprint 0. No se iniciará ninguna implementación sin la autorización expresa de Alan para el Sprint 1.*
