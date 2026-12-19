/** Descripción de rutas para el integrador (`app/routes.tsx` / `app/navigation.ts`). */
export const routes = [
  {
    path: '/configuracion/planificacion',
    label: 'Planificación (catálogos)',
    permission: 'schedule.read', // la lectura de catálogos exige schedule.read o catalog.write
    alternatePermissions: ['catalog.write'],
    load: () => import('./SchedulingConfigPage'),
  },
] as const;
