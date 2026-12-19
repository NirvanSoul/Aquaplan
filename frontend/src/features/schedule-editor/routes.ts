/** Descripción de la ruta para que el integrador la cablee en app/routes.tsx y navigation.ts. */
export const scheduleEditorRoutes = {
  path: 'horarios/:versionId',
  permission: 'schedule.read',
  what: 'el editor de horarios',
  /** Carga diferida: `lazy(() => scheduleEditorRoutes.load())` (el módulo exporta `default` y `ScheduleEditorPage`). */
  load: () => import('./ScheduleEditorPage'),
  /** Enlace a una versión concreta. */
  href: (versionId: string) => `/horarios/${versionId}`,
} as const;
