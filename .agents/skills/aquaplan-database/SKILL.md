---
name: aquaplan-database
description: "Modificar esquema, consultas o importaciones PostgreSQL. Usar en tareas de AquaPlan de este ámbito."
---
# aquaplan-database
Borrador original del proyecto v0.1.

1. Leer AGENTS.md y BIBLE.md desde la raíz de AquaPlan.
2. Consultar docs/DATA_MODEL.md, docs/BUSINESS_RULES.md desde la raíz.
3. Comprobar vigencias, claves, constraints y staging. Diseñar migración reversible o plan de restauración. Probar transacciones y concurrencia contra PostgreSQL aislado. No exponer datos corporativos ni reescribir histórico.
4. Documentar cambios, pruebas, decisiones pendientes y alcance del sprint. No alterar reglas confirmadas sin autorización.
