import { Download } from 'lucide-react';
import { useCallback, useMemo, useState } from 'react';
import { useParams } from 'react-router';
import { ApiError } from '../../shared/api/client';
import { describeMutationError } from '../../shared/api/errorMessages';
import { formatDate } from '../../shared/lib/dates';
import { useDebouncedValue } from '../../shared/lib/useDebouncedValue';
import {
  Badge,
  Banner,
  Button,
  Dialog,
  DialogContent,
  EmptyState,
  ErrorState,
  Input,
  Label,
  LoadingState,
  Select,
} from '../../shared/ui';
import { hasPermission, useMe } from '../auth/useMe';
import {
  exportCsvUrl,
  useActivities,
  useCoverage,
  useDeleteShift,
  useFindings,
  useSchedule,
  useShiftTemplates,
} from './api';
import { activityAbbr, activityStyle, KIND_LABEL } from './activityStyle';
import { BulkBar } from './BulkBar';
import { cellKey } from './cells';
import { DayView } from './DayView';
import { FindingsPanel } from './FindingsPanel';
import { ScheduleGrid } from './ScheduleGrid';
import type { FocusTarget } from './ScheduleGrid';
import { ShiftEditor } from './ShiftEditor';
import { daysBetween, dayLabelLong } from './time';
import type { Finding, ScheduleStatus, Shift } from './types';

const STATUS: Record<
  ScheduleStatus,
  { label: string; tone: 'info' | 'success' | 'warning' | 'neutral' }
> = {
  draft: { label: 'Borrador', tone: 'info' },
  in_review: { label: 'En revisión', tone: 'warning' },
  published: { label: 'Publicado', tone: 'success' },
  superseded: { label: 'Sustituido', tone: 'neutral' },
  discarded: { label: 'Descartado', tone: 'neutral' },
};

export function ScheduleEditorPage() {
  const { versionId = '' } = useParams();
  return <ScheduleEditor versionId={versionId} />;
}
export default ScheduleEditorPage;

export function ScheduleEditor({ versionId }: { versionId: string }) {
  const me = useMe();
  const detail = useSchedule(versionId);
  const findingsQ = useFindings(versionId);
  const acts = useActivities();
  const tpls = useShiftTemplates();

  const [view, setView] = useState<'week' | 'day'>('week');
  const [dayChoice, setDayChoice] = useState<string | null>(null);
  const [search, setSearch] = useState('');
  const q = useDebouncedValue(search.trim().toLowerCase(), 200);
  const [team, setTeam] = useState('');
  const [onlyFindings, setOnlyFindings] = useState(false);
  const [onlyNoShift, setOnlyNoShift] = useState(false);
  const [selected, setSelected] = useState<ReadonlySet<string>>(new Set());
  const [editing, setEditing] = useState<{ employeeId: string; date: string } | null>(null);
  const [deleting, setDeleting] = useState<Shift | null>(null);
  const [focus, setFocus] = useState<FocusTarget | null>(null);
  const [showFindings, setShowFindings] = useState(true);
  const del = useDeleteShift(versionId);

  const data = detail.data;
  const dates = useMemo(
    () => (data ? daysBetween(data.version.period_start, data.version.period_end_exclusive) : []),
    [data],
  );
  const day = dayChoice && dates.includes(dayChoice) ? dayChoice : (dates[0] ?? null);
  const coverage = useCoverage(versionId, view === 'day' ? day : null);

  const shiftsByCell = useMemo(
    () => new Map((data?.shifts ?? []).map((s) => [cellKey(s.employee_id, s.work_date), s])),
    [data],
  );
  const shiftsById = useMemo(() => new Map((data?.shifts ?? []).map((s) => [s.id, s])), [data]);
  const empMap = useMemo(() => new Map((data?.employees ?? []).map((e) => [e.id, e])), [data]);
  const names = useMemo(
    () => new Map((data?.employees ?? []).map((e) => [e.id, e.display_name])),
    [data],
  );
  const activityMap = useMemo(() => new Map((acts.data ?? []).map((a) => [a.id, a])), [acts.data]);

  const findings: Finding[] = useMemo(() => findingsQ.data?.findings ?? [], [findingsQ.data]);
  const { findingsByCell, findingEmployees, findingsByShift } = useMemo(() => {
    const byCell = new Map<string, Finding[]>();
    const byShift = new Map<string, Finding[]>();
    const emps = new Set<string>();
    for (const f of findings) {
      const sh = f.shift_id ? shiftsById.get(f.shift_id) : undefined;
      const emp = f.employee_id ?? sh?.employee_id;
      if (emp) emps.add(emp);
      const date = sh?.work_date ?? f.work_date;
      if (emp && date) {
        const k = cellKey(emp, date);
        const l = byCell.get(k);
        if (l) l.push(f);
        else byCell.set(k, [f]);
      }
      if (sh) {
        const l = byShift.get(sh.id);
        if (l) l.push(f);
        else byShift.set(sh.id, [f]);
      }
    }
    return { findingsByCell: byCell, findingEmployees: emps, findingsByShift: byShift };
  }, [findings, shiftsById]);

  const withShift = useMemo(() => new Set((data?.shifts ?? []).map((s) => s.employee_id)), [data]);
  const teams = useMemo(() => {
    const m = new Map<string, string>();
    for (const e of data?.employees ?? []) if (e.team) m.set(e.team.id, e.team.name);
    return [...m].sort((a, b) => a[1].localeCompare(b[1], 'es', { numeric: true }));
  }, [data]);
  const employees = useMemo(
    () =>
      (data?.employees ?? []).filter(
        (e) =>
          (!q || e.display_name.toLowerCase().includes(q)) &&
          (!team || e.team?.id === team) &&
          (!onlyFindings || findingEmployees.has(e.id)) &&
          (!onlyNoShift || !withShift.has(e.id)),
      ),
    [data, q, team, onlyFindings, onlyNoShift, findingEmployees, withShift],
  );

  const goto = useCallback((employeeId: string, date: string | null) => {
    if (date) setDayChoice(date);
    setFocus((f) => ({ employeeId, date, nonce: (f?.nonce ?? 0) + 1 }));
  }, []);

  if (detail.isPending) return <LoadingState label="Cargando horario…" rows={6} />;
  if (detail.isError || !data)
    return <ErrorState error={detail.error} onRetry={() => void detail.refetch()} />;

  const v = data.version;
  const canWrite = hasPermission(me.data, 'schedule.write') && v.status === 'draft';
  const st = STATUS[v.status];
  const openEditor = (employeeId: string, date: string) => setEditing({ employeeId, date });
  const closeEditor = () => {
    if (editing) goto(editing.employeeId, editing.date);
    setEditing(null);
  };

  const editEmp = editing ? empMap.get(editing.employeeId) : undefined;
  const editShift = editing
    ? shiftsByCell.get(cellKey(editing.employeeId, editing.date))
    : undefined;
  const delErr = del.error instanceof ApiError ? del.error : null;

  return (
    <section aria-labelledby="t-se" className="space-y-3">
      <header className="flex flex-wrap items-center gap-3">
        <h1 id="t-se" className="text-xl font-semibold text-primary">
          {v.label}
        </h1>
        <Badge tone={st.tone}>{st.label}</Badge>
        <span className="text-sm text-muted">
          {v.unit.name} · {formatDate(v.period_start)} –{' '}
          {formatDate(dates[dates.length - 1] ?? v.period_start)} · {data.employees.length} personas
          · {data.shifts.length} turnos
        </span>
        <div className="ml-auto flex items-center gap-2">
          <Button asChild>
            <a href={exportCsvUrl(versionId)} download>
              <Download aria-hidden="true" className="size-4" />
              Exportar CSV
            </a>
          </Button>
        </div>
      </header>

      {!canWrite ? (
        <Banner tone="info">
          Modo solo lectura:{' '}
          {v.status !== 'draft'
            ? 'solo los borradores se pueden editar.'
            : 'tu identidad no tiene permiso de escritura en horarios.'}
        </Banner>
      ) : null}

      <div className="flex flex-wrap items-end gap-3">
        <div className="w-56">
          <Label htmlFor="se-q">Buscar persona</Label>
          <Input
            id="se-q"
            type="search"
            value={search}
            onChange={(e) => setSearch(e.target.value)}
          />
        </div>
        <div className="w-44">
          <Label htmlFor="se-team">Equipo</Label>
          <Select id="se-team" value={team} onChange={(e) => setTeam(e.target.value)}>
            <option value="">Todos</option>
            {teams.map(([id, name]) => (
              <option key={id} value={id}>
                {name}
              </option>
            ))}
          </Select>
        </div>
        <label className="flex items-center gap-1 pb-2 text-sm">
          <input
            type="checkbox"
            checked={onlyFindings}
            onChange={(e) => setOnlyFindings(e.target.checked)}
          />
          Solo con hallazgos
        </label>
        <label className="flex items-center gap-1 pb-2 text-sm">
          <input
            type="checkbox"
            checked={onlyNoShift}
            onChange={(e) => setOnlyNoShift(e.target.checked)}
          />
          Solo sin turnos
        </label>
        <div role="group" aria-label="Vista" className="flex gap-1 pb-0.5">
          <Button
            size="sm"
            variant={view === 'week' ? 'primary' : 'secondary'}
            aria-pressed={view === 'week'}
            onClick={() => setView('week')}
          >
            Semana
          </Button>
          <Button
            size="sm"
            variant={view === 'day' ? 'primary' : 'secondary'}
            aria-pressed={view === 'day'}
            onClick={() => setView('day')}
          >
            Día
          </Button>
        </div>
        {view === 'day' ? (
          <div className="w-52">
            <Label htmlFor="se-day">Fecha</Label>
            <Select id="se-day" value={day ?? ''} onChange={(e) => setDayChoice(e.target.value)}>
              {dates.map((d) => (
                <option key={d} value={d}>
                  {dayLabelLong(d)}
                </option>
              ))}
            </Select>
          </div>
        ) : null}
        <Button
          size="sm"
          className="mb-0.5"
          aria-pressed={showFindings}
          onClick={() => setShowFindings((s) => !s)}
        >
          {showFindings ? 'Ocultar hallazgos' : `Mostrar hallazgos (${findings.length})`}
        </Button>
      </div>

      {canWrite && view === 'week' ? (
        <BulkBar
          scheduleId={versionId}
          selected={selected}
          shiftsByCell={shiftsByCell}
          names={names}
          templates={tpls.data ?? []}
          onClear={() => setSelected(new Set())}
        />
      ) : null}

      <div className="flex items-start gap-4">
        <div className="min-w-0 flex-1 space-y-2">
          {employees.length === 0 ? (
            <EmptyState title="Ninguna persona coincide" hint="Cambia o quita los filtros." />
          ) : view === 'week' ? (
            <ScheduleGrid
              employees={employees}
              dates={dates}
              shiftsByCell={shiftsByCell}
              findingsByCell={findingsByCell}
              activities={activityMap}
              selected={selected}
              onSelectionChange={setSelected}
              onOpen={openEditor}
              onDelete={setDeleting}
              canWrite={canWrite}
              focusTarget={focus}
            />
          ) : day ? (
            <DayView
              date={day}
              employees={employees}
              shiftsByCell={shiftsByCell}
              findingsByCell={findingsByCell}
              activities={activityMap}
              coverage={coverage.data}
              coverageState={coverage.isError ? 'error' : coverage.isPending ? 'loading' : 'ok'}
              onOpen={openEditor}
            />
          ) : null}

          <section
            aria-label="Leyenda de actividades"
            className="flex flex-wrap gap-x-4 gap-y-1 text-xs"
          >
            <span className="font-medium">Leyenda:</span>
            {(acts.data ?? []).map((a) => (
              <span key={a.id} className="flex items-center gap-1">
                <span
                  aria-hidden="true"
                  className="inline-block h-3 w-6 rounded-sm ring-1 ring-border"
                  style={activityStyle(a)}
                />
                {activityAbbr(a)} {a.name} ({KIND_LABEL[a.kind]})
              </span>
            ))}
            <span>Iconos: edificio = presencial, portátil = remoto</span>
          </section>
        </div>
        {showFindings ? (
          <FindingsPanel
            findings={findings}
            employees={empMap}
            shiftsById={shiftsById}
            onGo={goto}
            loading={findingsQ.isPending}
          />
        ) : null}
      </div>

      {editing && editEmp ? (
        <ShiftEditor
          scheduleId={versionId}
          employee={editEmp}
          date={editing.date}
          shift={editShift}
          activities={acts.data ?? []}
          templates={tpls.data ?? []}
          findings={editShift ? (findingsByShift.get(editShift.id) ?? []) : []}
          readOnly={!canWrite}
          onClose={closeEditor}
          onReload={() => detail.refetch()}
          onDelete={(s) => {
            setEditing(null);
            setDeleting(s);
          }}
        />
      ) : null}

      <Dialog
        open={!!deleting}
        onOpenChange={(o) => !o && !del.isPending && (setDeleting(null), del.reset())}
      >
        <DialogContent
          title="Eliminar turno"
          description={
            deleting
              ? `${names.get(deleting.employee_id) ?? ''}, ${dayLabelLong(deleting.work_date)}: se eliminará el turno y sus actividades.`
              : undefined
          }
        >
          {delErr ? (
            <Banner tone="danger" className="mb-3">
              {describeMutationError(delErr)}
              {delErr.code === 'revision_conflict' ? (
                <Button
                  size="sm"
                  className="ml-2"
                  onClick={() => {
                    del.reset();
                    setDeleting(null);
                    void detail.refetch();
                  }}
                >
                  Recargar turno
                </Button>
              ) : null}
            </Banner>
          ) : null}
          <div className="flex justify-end gap-2">
            <Button onClick={() => (setDeleting(null), del.reset())} disabled={del.isPending}>
              Cancelar
            </Button>
            <Button
              variant="danger"
              disabled={del.isPending}
              onClick={() =>
                deleting &&
                del.mutate(
                  { shiftId: deleting.id, revision: deleting.revision },
                  {
                    onSuccess: () => {
                      goto(deleting.employee_id, deleting.work_date);
                      setDeleting(null);
                    },
                  },
                )
              }
            >
              {del.isPending ? 'Eliminando…' : 'Eliminar turno'}
            </Button>
          </div>
        </DialogContent>
      </Dialog>
    </section>
  );
}
