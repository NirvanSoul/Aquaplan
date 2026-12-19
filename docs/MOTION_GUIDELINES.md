# Motion Guidelines
v0.1 · Motion sutil al servicio de comprensión, no espectáculo.

| Interacción | Duración inicial | Patrón |
|---|---:|---|
| Hover/focus | 100–150 ms | Color/borde; focus inmediato y visible |
| Pulsación | 100–150 ms | Cambio de color, leve escala solo si no mueve layout |
| Tabs | 150–220 ms | Indicador y fade, desplazamiento 2–4 px máximo |
| Dropdown | 150–200 ms | Fade y leve translate; cierre rápido |
| Modal / drawer | 180–250 ms | Fade y desplazamiento discreto, focus restaurado |
| Panel expandible | 180–250 ms | Altura medida solo si necesario |
| Navegación | 180–250 ms | Fade leve, conservar orientación y scroll lógico |
| Gráfica | 250–350 ms | Actualizar valores sin distraer |
| Progreso | Según operación | Determinado si hay dato real; indeterminado si no |

CSS transitions/animations primero, Motion para React candidato para casos complejos tras revisar licencia y rendimiento. View Transitions opcional con detección y fallback, no dependencia de un navegador concreto. Tokens centralizados fast=150ms, normal=220ms, slow=300ms, easing ease-out para entrada, ease-in breve salida. Preferir opacity/transform; evitar animación masiva de layout en grilla, blur y sombras costosas. No animar cada fila en scroll o refresco. Ninguna animación bloquea acciones ni retrasa feedback útil. Spinner no sustituye resultado; nunca fingir porcentaje/éxito, mostrar estado del job. Skeleton conserva estructura; loading largo indica contexto y opción cancelar si soportada. Respetar prefers-reduced-motion: eliminar desplazamiento/escala/transiciones no esenciales; estados y progreso comprensibles sin animación. El cambio de página no debe esconder fallo de API. Verificar teclado, focus durante modales, tab state, contraste, CLS y rendimiento en Chrome/Edge.
