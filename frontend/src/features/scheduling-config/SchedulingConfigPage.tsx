import { useRef, useState } from 'react';
import type { KeyboardEvent } from 'react';
import { Banner } from '../../shared/ui';
import { hasGlobalPermission, useMe } from '../auth/useMe';
import { ActivitiesTab } from './ActivitiesTab';
import { CalendarsTab } from './CalendarsTab';
import { ProfilesTab } from './ProfilesTab';
import { TemplatesTab } from './TemplatesTab';

const TABS = [
  { id: 'activities', label: 'Actividades', Panel: ActivitiesTab },
  { id: 'profiles', label: 'Perfiles de jornada', Panel: ProfilesTab },
  { id: 'templates', label: 'Plantillas de turno', Panel: TemplatesTab },
  { id: 'calendars', label: 'Calendarios', Panel: CalendarsTab },
] as const;

export function SchedulingConfigPage() {
  const me = useMe();
  const canWrite = hasGlobalPermission(me.data, 'catalog.write');
  const [active, setActive] = useState<(typeof TABS)[number]['id']>('activities');
  const refs = useRef<Record<string, HTMLButtonElement | null>>({});

  const onKey = (e: KeyboardEvent, i: number) => {
    const last = TABS.length - 1;
    const targets: Record<string, number> = {
      ArrowRight: i === last ? 0 : i + 1,
      ArrowLeft: i === 0 ? last : i - 1,
      Home: 0,
      End: last,
    };
    const n = targets[e.key];
    const tab = n === undefined ? undefined : TABS[n];
    if (!tab) return;
    e.preventDefault();
    setActive(tab.id);
    refs.current[tab.id]?.focus();
  };
  const Current = TABS.find((t) => t.id === active)!.Panel;

  return (
    <section aria-labelledby="t-cfg">
      <h1 id="t-cfg" className="mb-3 text-xl font-semibold text-primary">
        Configuración de planificación
      </h1>
      <Banner tone="info" className="mb-4 rounded-md">
        Los valores marcados con «(demo)» son datos sintéticos pendientes de confirmación; no son
        política real de AquaService.
      </Banner>
      <div
        role="tablist"
        aria-label="Catálogos de planificación"
        className="mb-4 flex gap-1 border-b border-border"
      >
        {TABS.map((t, i) => {
          const sel = t.id === active;
          return (
            <button
              key={t.id}
              ref={(el) => {
                refs.current[t.id] = el;
              }}
              role="tab"
              type="button"
              id={`tab-${t.id}`}
              aria-selected={sel}
              aria-controls={`panel-${t.id}`}
              tabIndex={sel ? 0 : -1}
              onClick={() => setActive(t.id)}
              onKeyDown={(e) => onKey(e, i)}
              className={`-mb-px cursor-pointer border-b-2 px-4 py-2 font-medium ${sel ? 'border-primary text-primary' : 'border-transparent text-muted hover:text-text'}`}
            >
              {t.label}
            </button>
          );
        })}
      </div>
      <div role="tabpanel" id={`panel-${active}`} aria-labelledby={`tab-${active}`}>
        <Current canWrite={canWrite} />
      </div>
    </section>
  );
}

export default SchedulingConfigPage;
