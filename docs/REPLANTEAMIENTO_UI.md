# Replanteamiento: AquaPlan como "calendario con esteroides"

2026-12-19 · PROPUESTA del integrador a partir del mensaje de Alan · No modifica BIBLE/ROADMAP hasta su aprobación.

## Qué pidió Alan (prioridad real)
1. **Calendario** donde se vea a todo el mundo a la vez: nombre, color, clic para ver la jornada de esa persona en el día, buscador.
2. **Necesidades por día**: cuántas personas hacen falta cada día (y en cada franja), suministrables al programa.
3. **Propuesta automática**: con las necesidades y la fuerza operativa disponible, el programa organiza el calendario y lo muestra ("así debería quedar").
4. **Datos**: Excel 2025 y 2026 → comparar días concretos (p. ej. 13-ago-2025 vs 13-ago-2026: cuánto nos quedamos cortos) y proyectar 2027.
5. **Registro de personas** con identificador, a partir de un Excel nuevo con la fuerza operativa actual. Los Excel viejos solo se analizan y reorganizan.
6. **Sencillez**: tiene que entenderse como una app de calendario. Reuniones, formaciones y descansos son variables y no deben pedirse como configuración previa.

## Diagnóstico honesto
Los Sprints 1–2 siguieron los documentos (sistema WFM genérico, catálogos configurables, interfaz "densa") y priorizaron el editor y la configuración antes que la **necesidad** y la **propuesta automática**, que para Alan son lo principal. El backend sigue siendo válido (personas, organización, permisos, auditoría, turnos con validación, versiones y publicación); **lo que se rehace es la experiencia**.

## Nueva estructura (4 pantallas, sin jerga)
| Pantalla | Para qué | Qué se ve |
|---|---|---|
| **Calendario** (inicio) | Ver y ajustar el plan | Filas = personas (nombre, color, departamento), línea de tiempo día/semana, buscador, filtros por departamento. Arriba, una fila de **necesarios vs planificados** por franja (déficit/exceso con número, no solo color). Clic en persona → panel con su jornada del día. Botón **"Proponer calendario"**. |
| **Necesidades** | Decidir cuánta gente hace falta | Por día y franja: histórico 2025 vs 2026, déficit observado, propuesta 2027 editable (Bea puede corregir a mano). |
| **Personas** | Fuerza operativa | Lista con identificador, departamento, jornada (6 h / 8 h), modalidad, color; importación desde el Excel nuevo. |
| **Ajustes** (oculto, solo administración) | Catálogos | Lo que hoy está en "Catálogos de planificación", con valores por defecto para que nadie tenga que tocarlo. |

Reuniones, formaciones y otros: se añaden **sobre el calendario** como un evento puntual (clic en la franja → "Añadir reunión"), sin código ni catálogo previo.

## Motor de propuesta (determinista, explicable)
1. Entrada: necesidades por día/franja, personas disponibles (jornada, departamento, modalidad), reglas confirmadas (franja 08:30–18:30, 8 h + 1 h almuerzo no retribuido, 6 h, 6 h llamadas + 2 h otros canales).
2. Algoritmo inicial voraz (sin IA): repartir entradas y almuerzos escalonados para cubrir las franjas con más déficit, respetando reglas duras.
3. Salida: un **borrador** con explicación ("faltan 3 personas el martes de 11:00 a 12:30"), que Bea revisa, ajusta y publica.
4. Solver de optimización (I10) solo si el voraz no basta, tras compararlos.

## Datos (Excel 2025/2026 y Excel nuevo)
- Carpeta `Excel/` en el proyecto, **ignorada por Git** (verificado): nunca se sube al repositorio público.
- Análisis local por el integrador: hojas, columnas, fechas, colores, calidad; diccionario de datos y comparativas. A los agentes de apoyo solo se les pasan estructuras y datos sintéticos, no los datos reales.
- Importación con vista previa y errores por fila (IMP-01/02).

## Sprints replanificados (propuesta)
| Sprint | Resultado |
|---|---|
| **R1 Interfaz** | Elegir librería de calendario (investigación de licencias en curso), nuevo diseño simple, pantalla Calendario con los datos actuales, panel de persona, buscador; catálogos a Ajustes. |
| **R2 Datos y necesidades** | Análisis de los Excel, importación de personas (Excel nuevo), pantalla Necesidades con comparativa 2025 vs 2026 → 2027. |
| **R3 Propuesta automática** | Botón "Proponer calendario", explicación de déficits, revisión y publicación (el backend de publicación del S3 ya está en marcha). |
| Después | Ausencias, swaps, clima/backtesting, piloto, integraciones (ROADMAP I05–I12). |

## Preguntas para Alan
1. Comparativa de días: ¿misma **fecha** (13-ago vs 13-ago) o mismo **día de la semana** (2.º miércoles de agosto)? Las llamadas suelen depender mucho del día de la semana.
2. ¿La necesidad se expresa por **día** o también por **franja de 30 min**? ¿El Excel trae llamadas por franja?
3. ¿Qué significa el **color** de cada persona: departamento, modalidad, tipo de jornada u otro?
4. ¿Confirmas que estás autorizado a usar estos Excel en AquaPlan en tu equipo (Q01)?
