import { Suspense, lazy } from 'react';
import type { ReactNode } from 'react';
import type { RouteObject } from 'react-router';
import { Navigate } from 'react-router';
import { LoginPage } from '../features/auth/LoginPage';
import { RequireAuth } from '../features/auth/RequireAuth';
import { NoAccess, RequirePermission } from '../features/auth/RequirePermission';
import { useMe } from '../features/auth/useMe';
import { LoadingState } from '../shared/ui/States';
import { AppLayout } from './AppLayout';
import { visibleNav } from './navigation';

// Carga diferida por pantalla: el bundle inicial solo contiene login y layout.
const AuditPage = lazy(() =>
  import('../features/audit/AuditPage').then((m) => ({ default: m.AuditPage })),
);
const OrganizationPage = lazy(() =>
  import('../features/organization/OrganizationPage').then((m) => ({
    default: m.OrganizationPage,
  })),
);
const WorkforcePage = lazy(() =>
  import('../features/workforce/WorkforcePage').then((m) => ({ default: m.WorkforcePage })),
);
const ScheduleVersionsPage = lazy(
  () => import('../features/schedule-versions/ScheduleVersionsPage'),
);
const ScheduleEditorPage = lazy(() => import('../features/schedule-editor/ScheduleEditorPage'));
const SchedulingConfigPage = lazy(
  () => import('../features/scheduling-config/SchedulingConfigPage'),
);
const ScheduleSpikePage = lazy(() => import('../features/schedule-spike/ScheduleSpikePage'));

function Lazy({ children }: { children: ReactNode }) {
  return (
    <Suspense fallback={<LoadingState label="Cargando pantalla…" rows={4} />}>{children}</Suspense>
  );
}

function IndexRedirect() {
  const me = useMe();
  const first = visibleNav(me.data)[0];
  return first ? <Navigate to={first.to} replace /> : <NoAccess />;
}

export const routes: RouteObject[] = [
  { path: '/login', element: <LoginPage /> },
  {
    element: <RequireAuth />,
    children: [
      {
        element: <AppLayout />,
        children: [
          { index: true, element: <IndexRedirect /> },
          {
            path: 'organizacion',
            element: (
              <RequirePermission permission="org.read" what="la organización">
                <Lazy>
                  <OrganizationPage />
                </Lazy>
              </RequirePermission>
            ),
          },
          {
            path: 'plantilla',
            element: (
              <RequirePermission permission="workforce.read" what="la plantilla">
                <Lazy>
                  <WorkforcePage />
                </Lazy>
              </RequirePermission>
            ),
          },
          {
            path: 'horarios',
            element: (
              <RequirePermission permission="schedule.read" what="los horarios">
                <Lazy>
                  <ScheduleVersionsPage />
                </Lazy>
              </RequirePermission>
            ),
          },
          {
            path: 'horarios/:versionId',
            element: (
              <RequirePermission permission="schedule.read" what="el editor de horarios">
                <Lazy>
                  <ScheduleEditorPage />
                </Lazy>
              </RequirePermission>
            ),
          },
          {
            path: 'configuracion/planificacion',
            element: (
              <RequirePermission
                permission="schedule.read"
                alsoAllowed={['catalog.write']}
                what="los catálogos de planificación"
              >
                <Lazy>
                  <SchedulingConfigPage />
                </Lazy>
              </RequirePermission>
            ),
          },
          {
            path: 'auditoria',
            element: (
              <RequirePermission permission="audit.read" what="la auditoría">
                <Lazy>
                  <AuditPage />
                </Lazy>
              </RequirePermission>
            ),
          },
          {
            path: 'prototipo-rejilla',
            element: (
              <RequirePermission permission="workforce.read" what="el prototipo de rejilla">
                <Lazy>
                  <ScheduleSpikePage />
                </Lazy>
              </RequirePermission>
            ),
          },
          { path: '*', element: <p>Página no encontrada.</p> },
        ],
      },
    ],
  },
];
