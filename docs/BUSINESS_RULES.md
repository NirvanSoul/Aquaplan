# Reglas de negocio y flujos
v0.1 · Complemento de BIBLE.md §4–5. CONF = comunicado; PROP = propuesta; PEND = validar.

## Reglas temporales y organizativas
- BR-01 CONF: apertura de servicios 08:30–18:30 y 20 intervalos de 30 min; configuración debe admitir otros horarios/festivos.
- BR-02 CONF: 6 h y descanso 15 min flexible; no decidir automáticamente el momento sin política aprobada. PROP: representar intervalo comunicado o capacidad esperada, no ambos a la vez.
- BR-03 CONF: 8 h incluye almuerzo 60 min programado y 2 h finales de otros canales. Ejemplo aritmético 5 llamadas +1 descanso+2 otros si almuerzo en primeras 6 h; PEND confirmación. No contabilizar 6+2+1=9.
- BR-04 CONF: supervisor jornada 8 h; actividad y descansos propios; no sumar como gestor salvo competencia/asignación explícita. Niveles superiores: horarios manuales/configurables.
- BR-05 CONF: movilidad interdepartamental limitada, movilidad de canal posible. PROP: cada asignación requiere competencia/permiso vigente; no inferir por nombre del puesto.
- BR-06 PROP: intervalos semiaabiertos [inicio, fin), sin solape incompatible; un descanso es indisponibilidad, no otra persona. Zona horaria por calendario, no inferir Portugal desde nombre.
- BR-07 PROP: verificar jornada diaria/semanal, descansos, disponibilidad, permisos, vigencia de contrato y reglas autorizadas. No codificar límites laborales no ratificados.
- BR-08 PROP: política por unidad, puesto/contrato y empleado con vigencia; resolver precedencia explícita. Restricciones obligatorias no relajables por preferencia ni excepción sin autoridad y fundamento permitido. Valores operativos editables con validación y auditoría.
- BR-09 PROP: estados y colores configurables, pero códigos semánticos estables (ej. ausencia) separados de color. Modalidad (presencial/remoto), turno, actividad y estado independientes.
- BR-10 PROP: unidad sin borrado cuando referenciada; archivar con fecha, prohibir ciclo jerárquico y pertenencia conflictiva; responsable puede dirigir más de un equipo si autorizado.

## Ciclo de planificación
Borrador → revisión → publicado → sustituido/cerrado. El borrador puede editarse; publicado se cambia con nueva revisión/evento auditado. Revertir crea nueva revisión, no borra el pasado. Importación de un horario descartado entra como escenario/borrador, nunca como publicado o realizado. Separar snapshots y eventos de ejecución. Guardar fecha efectiva y fecha de registro. Cierre histórico no impide corrección autorizada con motivo.

**Criterios:** comparación de dos versiones; deshacer sin alterar anterior; conflicto de editor detectado por versión; export con revisión y fecha; un escenario no cambia datos oficiales.

## Conducción y estados
Ausencia, permiso, vacaciones, baja, formación, reuniones, separación/fuera de servicio, reincorporación, cambio de modalidad, cambio de turno. Catálogo editable y equivalencias confirmadas. Registrar inicio/fin, actor, estado, motivo operativo mínimo, alcance; ausencia médica sin diagnóstico ni documento clínico. Disponibilidad planificada ≠ presencia ≠ disponibilidad confirmada en llamadas. Si no hay integración de estado actual, etiquetar estimado/última actualización, no «en vivo» del teléfono.

## Intercambio bilateral
Estado propuesto: pendiente destinatario → aceptado por ambos → validación → pendiente autorización o aplicado, o rechazado por regla, caducado o cancelado. Si la empresa no aprueba automatización, todas pasan a autorización. Aceptación específica de versión/fecha/turnos; no supone un cambio aplicado.

1. Solicitante elige turno publicado y contraparte autorizada. Mostrar solo datos necesarios de la contraparte.
2. Crear solicitud con instantánea de asignaciones, iniciador, destinatario y fecha de caducidad configurable.
3. Destinatario acepta/rechaza; registrar identidad, versión y momento. Solicitante ya ha consentido al enviar.
4. Validar ambos contratos, duración y horas, descansos, ausencias, solapes, competencias, modalidad, plazo, cobertura por bloque y autoridad. Falta dato/política → revisión, nunca asumir.
5. Bajo transacción bloquear los turnos, personas y ámbitos de cobertura afectados en orden estable (o aislamiento serializable con reintentos controlados); volver a comprobar versiones y reglas vigentes. Aplicar ambas asignaciones, auditoría, notificación outbox juntos o ninguna.
6. Notificar resultado, conservar historial. Si horario cambia o caduca antes de aplicar, invalidar/requerir consentimiento actualizado. Idempotencia contra doble clic y reintentos.

Intercambio de turnos con actividades, descansos o unidades distintas no debe copiar ciegamente actividades de otro empleado. Recalcular según política; si no está definida, revisión manual. Reglas duras no anulables por operador. Déficit de cobertura puede requerir autorización solo si la política lo permite. Las notificaciones no determinan el éxito de la transacción.

**Pruebas mínimas:** doble aceptación, dos solicitudes por mismo turno, aceptación simultánea en bloques que comparten cobertura, baja entre aceptación y aplicación, incompatibilidad de competencias, cambios de versión, usuario sin permiso, rollback, vencimiento, aceptación/rechazo y notificación fallida.

## Permisos propuestos
Gestor: propio calendario y solicitudes autorizadas. Supervisor: equipo/unidad aprobada, registro operativo. Bea: planificación global y simulaciones, publicación si autorizada. Dirección: métricas agregadas y supervisión; administración: configuración según permiso, no acceso universal por defecto. IT: operación técnica sin acceso funcional innecesario. Matriz final con Ana/IT/RH. Separar permiso de ver, editar, aprobar, publicar, exportar, administrar, ajustar política, ver ausencia. Auditar especialmente exportación y cambios de reglas.
