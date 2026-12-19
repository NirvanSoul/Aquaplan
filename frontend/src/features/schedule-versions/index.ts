/** Descripción de rutas para el integrador (`app/routes.tsx` / `app/navigation.ts`). */
export const routes = [
  {
    path: '/horarios',
    label: 'Horarios',
    permission: 'schedule.read',
    load: () => import('./ScheduleVersionsPage'),
  },
] as const;
