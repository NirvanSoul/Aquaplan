# Sistema de diseño
v0.1 · Requisito visual transversal. CEX es herramienta de trabajo, no web de marketing.

## Tokens iniciales (no paleta oficial verificada)
| Token | Valor candidato | Uso |
|---|---|---|
| primary | #173B5B | Navegación, texto destacado, principal |
| sky | #69BCE8 | Selección, datos, acento |
| aqua | #30BFB9 | Progreso/selección/acento |
| bg | #F5F7FA | Fondo |
| surface | #FFFFFF | Superficies |
| muted | #64748B | Texto secundario |
| border | #DCE5EC | Separación discreta |
| danger | #DC2626 | Error, déficit, acción destructiva explícita |
| warning | #D97706 | Alerta |
| success | #16805B | Confirmación |
Tipografía sistema o Inter (licencia a revisar), 13–14 px base desktop, títulos 18–24 px, tamaños legibles; números tabulares, fechas formato local. Espaciado 4/8/12/16/24, radios 6–8, sombras mínimas. Usar variables CSS semánticas, no valores duplicados repartidos en JSX; validar contraste WCAG en pares reales (no confiar en que cualquier texto blanco sobre cielo/aqua cumpla). Colores no son únicos portadores de significado: icono, etiqueta, texto y leyenda. Sin glassmorphism, gradientes, ilustraciones ornamentales ni tarjetas redundantes; iconos Lucide candidatos. Modo oscuro no prioritario, tokens facilitarán evolución.

## Pantallas y navegación
- Resumen: próximos periodos, déficits, incidencias y acciones útiles.
- Horarios: día/semana/mes; grilla empleados × días o intervalos, agrupación por unidad/equipo, encabezados/columna nombre fijos, busca/filtros, estado, actividades con bloques, leyenda, selección múltiple y panel lateral; editar con teclado/formulario y drag opcional; conflictos antes de guardar. Diferenciar borrador y publicado.
- Conducción: planificado vs disponible vs necesidad, 20 intervalos, último refresco, incidentes, filtro unidad y coordinación; diferenciar estimado vs observado.
- Equipos: tabla y organigrama opcional; panel de ficha con supervisor, contrato, canal/competencias y vigencias.
- Necesidades/Previsión: gráfica real vs baseline vs forecast, tabla por bloque, bandas si disponibles, escenarios, fuentes/cortes y error de modelo. No rellenar nulos con 0.
- Mi horario: vista compacta personal, próximos turnos, solicitudes e intercambio en móvil/desktop autorizados; no listar otros horarios privados.
- Administración: catálogo/jerarquía, políticas versionadas y previsualización, roles, auditoría, import/export con errores por fila.
- Simulador: versión y escenario visibles, comparación cambios y restricciones; nunca botón ambiguo entre simular y publicar.
Sidebar compacta plegable; navegación por rol y breadcrumbs útiles; responsive en monitores CEX (prueba 1366×768 y 1920×1080) y móvil si permitido. No obligar scroll horizontal de página; grilla tiene scroll propio. Persistir preferencia no sensible si autorizada.

## Densidad y rendimiento
Virtualizar filas y columnas cuando convenga, render de celdas visible, agrupación/expansión, consultas por rango y ámbito. Tabla base TanStack Table + Virtual, personalizar visual original. No usar calendario premium de recursos sin licencia. React Big Calendar candidato para calendario personal, no para 900 filas sin benchmark. Drag-and-drop (dnd-kit) opcional y accesible por teclado: no confirmar cambio implícitamente si requiere autorización; patrón undo solo donde revierte mediante otra operación trazable.
ECharts para heatmaps y series, evitar ejes ilegibles; anotación de datos faltantes, tooltip con unidad, valores accesibles en tabla. No telemetría ni recursos de terceros no autorizados.
Estados: vacío (siguiente acción), loading/skeleton estable, error recuperable, offline, datos obsoletos, conflicto versión, éxito. Confirmar publicación/modificación masiva; errores cerca del dato. Focus visible, etiquetas, navegación teclado, contraste, tamaño táctil adecuado. Test de lectores de pantalla/zoom y reduced motion. No mostrar estados reales si solo planificados.
