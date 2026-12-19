# Roadmap preliminar por incrementos
v0.1 · Prioridad AquaPlan. Horas estimadas por tarea (personahoras de desarrollo, pruebas, documentación y demo); NO asignación confirmada ni compromiso de fechas. Una sola persona con apoyo de agentes; incluye trabajo de revisión humana. Si un bloque supera capacidad semanal, dividirlo en dos sprints con demo parcial y criterio medible. No contar espera de IT como desarrollo. Afinar después de perfilado y capacidad comunicada por Ana.

| Incremento | Horas preliminares | Resultado verificable y criterio |
|---|---:|---|
| I01 Descubrimiento y entorno | 10–16 | Inventario de archivos autorizado, diccionario preliminar, fixtures, proyecto PWA/API/DB local reproducible, revisión inicial dependencias. |
| I02 Importación y organización | 16–24 | Staging y mapa Excel, jerarquía/empleados/equipos/contratos con vigencia; informe de errores y conciliación. |
| I03 Editor de horarios | 20–32 | Vista semana/día, filtros, edición, actividades, descanso, supervisores; fixture 900; persistencia, validación y export básica. |
| I04 Versiones y publicación simulada | 12–20 | Borrador, revisión, publicación demo, historial, permisos y conflicto revisión. |
| I05 Conducción operativa | 16–24 | Incidencia/ausencia y recálculo disponibilidad; plan vs estimado/real; panel por unidad y bloque. |
| I06 Necesidades y Budget básico | 16–26 | Carga de expectativas y baseline si reglas confirmadas; diagnóstico en 20 bloques; error visible si faltan parámetros. |
| I07 Autoservicio y swaps | 24–40 | Dos cuentas demo, consentimiento, validación, autorización, transacción, notificaciones y pruebas de carreras. |
| I08 Históricos y clima | 18–30 | ETL 2025–26 y dataset meteorológico autorizado, calidad/procedencia; modelo sin/con clima si datos bastan. |
| I09 Backtesting | 16–28 | Comparación temporal reproducible, métricas y panel, diferencias con baseline; escenarios sin modificar publicación. |
| I10 Optimización | 24–40 | Benchmark solver y recomendaciones por unidad/semana con reglas duras, escenarios inviables explicados. |
| I11 Robustez y piloto local | 16–26 | E2E, carga, auditoría de permisos, restauración, accesibilidad; informe de limitaciones. |
| **Total local ampliado (I01–I11)** | **188–306** | Rango orientativo, sin integraciones ni despliegue corporativo garantizados. |
| I12 Integraciones y despliegue | 20–50+ | SSO/hosting/Power BI según IT, pruebas de seguridad y piloto autorizado; reestimar según acceso. |

No sumar este roadmap a estimaciones anteriores: reemplaza el desglose preliminar y agrupa tareas solapadas. Rango local ampliado no es MVP mínimo: después de I05 pueden existir entregables ya útiles. I06–I07 pueden reordenarse si Ana prioriza swaps, pero no aprobar automáticamente sin reglas/capacidad. I08–I10 dependen de datos y validación. Reservar incertidumbre y ajustar tras primer sprint.

## Conversión a sprints semanales
Capacidad neta = horas remuneradas asignadas menos reuniones y tareas no incluidas; incluir demo, pruebas y revisión en las estimaciones sin doble conteo. Ejemplo no comprometido: 10 h/semana → 19–31 semanas para total local ampliado; 20 h → 10–16 semanas. Ritmo real se aprende con horas y entregables. No pedir trabajo fuera de contrato para compensar. Si bloqueo de acceso, trabajar con fixtures/tests o documentación y mostrar qué falta.

## Plantilla de sprint
- Sprint N / fechas / capacidad asignada [pendiente].
- Objetivo observable (1–2 frases), IDs BIBLE, tareas/horas estimadas.
- Dependencias y responsables, decisiones abiertas.
- Criterios de aceptación verificables y demo de 10–15 min.
- Tests ejecutados y resultados, horas reales, desviación y razón.
- Ahorro/impacto: indicador, baseline, muestra, método, resultado (sin inventar).
- Estado: pendiente / en curso / bloqueado / validado; siguiente sprint y riesgos.

## Indicadores para Ana
Horas planificación/cambio de turno antes/después, proporción de trámites completados sin intervención autorizada, errores/rollback, tiempo para encontrar cobertura crítica, adopción, WAPE/MAE/sesgo, horas-agente déficit/exceso, fiabilidad de permisos y uptime de piloto si aplicable. Medir con muestras reales autorizadas, separar ahorro estimado de observado. Revisar cada semana; no vender ROI hipotético como medido.
