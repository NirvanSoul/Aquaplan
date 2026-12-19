import { Building2, CalendarDays, Grid3x3, History, SlidersHorizontal, Users } from 'lucide-react';
import type { Me } from '../shared/api/types';
import { hasPermission } from '../features/auth/useMe';

type NavItem = {
  to: string;
  label: string;
  Icon: typeof Users;
  permission: string;
  /** Permisos alternativos que también muestran la entrada. */
  alsoAllowed?: readonly string[];
};

export const NAV: readonly NavItem[] = [
  { to: '/horarios', label: 'Horarios', Icon: CalendarDays, permission: 'schedule.read' },
  { to: '/organizacion', label: 'Organización', Icon: Building2, permission: 'org.read' },
  { to: '/plantilla', label: 'Plantilla', Icon: Users, permission: 'workforce.read' },
  {
    to: '/configuracion/planificacion',
    label: 'Catálogos de planificación',
    Icon: SlidersHorizontal,
    permission: 'schedule.read',
    alsoAllowed: ['catalog.write'],
  },
  { to: '/auditoria', label: 'Auditoría', Icon: History, permission: 'audit.read' },
  {
    to: '/prototipo-rejilla',
    label: 'Prototipo rejilla (sintético)',
    Icon: Grid3x3,
    permission: 'workforce.read',
  },
];

export function visibleNav(me: Me | null | undefined) {
  return NAV.filter((n) =>
    [n.permission, ...(n.alsoAllowed ?? [])].some((p) => hasPermission(me, p)),
  );
}
