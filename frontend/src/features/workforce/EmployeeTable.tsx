import { createColumnHelper, tableFeatures, useTable, type Row } from '@tanstack/react-table';
import { useVirtualizer } from '@tanstack/react-virtual';
import { useEffect, useMemo, useRef, useState, type KeyboardEvent } from 'react';
import type { EmployeeListItem } from '../../shared/api/types';
import { cn } from '../../shared/lib/cn';
import { Badge } from '../../shared/ui';

const features = tableFeatures({});
const helper = createColumnHelper<typeof features, EmployeeListItem>();

export const ROW_HEIGHT = 40;
// Primera columna fija (sticky) + resto flexible; mismo grid en cabecera y filas.
const GRID = 'grid grid-cols-[16rem_14rem_12rem_12rem_7rem]';
const STICKY = 'sticky left-0 z-10';

export function EmployeeTable({
  data,
  selectedId,
  onSelect,
}: {
  data: EmployeeListItem[];
  selectedId: string | null;
  onSelect: (id: string) => void;
}) {
  const columns = useMemo(
    () =>
      helper.columns([
        helper.accessor('display_name', {
          id: 'name',
          header: 'Nombre',
          cell: (c) => (
            <span className="truncate">
              {c.getValue()}
              {c.row.original.is_supervisor ? (
                <Badge tone="info" className="ml-2">
                  Supervisor
                </Badge>
              ) : null}
            </span>
          ),
        }),
        helper.accessor((r) => r.unit?.name ?? '—', { id: 'unit', header: 'Unidad' }),
        helper.accessor((r) => r.team?.name ?? '—', { id: 'team', header: 'Equipo' }),
        helper.accessor((r) => r.position ?? '—', { id: 'position', header: 'Cargo' }),
        helper.accessor('status', {
          id: 'status',
          header: 'Estado',
          cell: (c) =>
            c.getValue() === 'active' ? (
              <Badge tone="success">Activo</Badge>
            ) : (
              <Badge>Inactivo</Badge>
            ),
        }),
      ]),
    [],
  );
  const table = useTable({ features, columns, data, getRowId: (r) => r.id });
  const rows = table.getRowModel().rows as Row<typeof features, EmployeeListItem>[];

  const parentRef = useRef<HTMLDivElement>(null);
  // eslint-disable-next-line react-hooks/incompatible-library -- API de TanStack Virtual; no se memoiza el resultado
  const virtualizer = useVirtualizer({
    count: rows.length,
    getScrollElement: () => parentRef.current,
    estimateSize: () => ROW_HEIGHT,
    overscan: 12,
  });
  const [active, setActive] = useState(0);
  const focusNext = useRef(false);
  const activeIdx = Math.min(active, Math.max(rows.length - 1, 0));

  useEffect(() => {
    if (!focusNext.current) return;
    focusNext.current = false;
    parentRef.current?.querySelector<HTMLElement>(`[data-index="${activeIdx}"]`)?.focus();
  });

  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    const last = rows.length - 1;
    let next: number;
    switch (e.key) {
      case 'ArrowDown':
        next = Math.min(activeIdx + 1, last);
        break;
      case 'ArrowUp':
        next = Math.max(activeIdx - 1, 0);
        break;
      case 'PageDown':
        next = Math.min(activeIdx + 10, last);
        break;
      case 'PageUp':
        next = Math.max(activeIdx - 10, 0);
        break;
      case 'Home':
        next = 0;
        break;
      case 'End':
        next = last;
        break;
      case 'Enter':
      case ' ': {
        const r = rows[activeIdx];
        if (r) onSelect(r.id);
        e.preventDefault();
        return;
      }
      default:
        return;
    }
    e.preventDefault();
    focusNext.current = true;
    setActive(next);
    virtualizer.scrollToIndex(next);
  };

  return (
    <div
      ref={parentRef}
      data-testid="employee-scroll"
      className="h-[calc(100vh-17rem)] min-h-64 overflow-auto rounded-md border border-border bg-surface"
    >
      <div
        role="table"
        aria-label="Plantilla"
        aria-rowcount={rows.length + 1}
        className="min-w-max"
      >
        <div role="rowgroup" className="sticky top-0 z-20">
          {table.getHeaderGroups().map((hg) => (
            <div key={hg.id} role="row" className={cn(GRID, 'bg-bg')}>
              {hg.headers.map((h, i) => (
                <div
                  key={h.id}
                  role="columnheader"
                  className={cn(
                    'border-b border-border bg-bg px-3 py-2 text-xs font-semibold text-muted uppercase',
                    i === 0 && STICKY,
                  )}
                >
                  <table.FlexRender header={h} />
                </div>
              ))}
            </div>
          ))}
        </div>
        <div
          role="rowgroup"
          style={{ height: virtualizer.getTotalSize() }}
          className="relative"
          onKeyDown={onKeyDown}
        >
          {virtualizer.getVirtualItems().map((v) => {
            const row = rows[v.index]!;
            const selected = row.id === selectedId;
            return (
              <div
                key={row.id}
                role="row"
                data-index={v.index}
                aria-rowindex={v.index + 2}
                aria-selected={selected}
                tabIndex={v.index === activeIdx ? 0 : -1}
                onClick={() => {
                  setActive(v.index);
                  onSelect(row.id);
                }}
                onFocus={() => setActive(v.index)}
                style={{ height: ROW_HEIGHT, transform: `translateY(${v.start}px)` }}
                className={cn(
                  GRID,
                  'absolute top-0 left-0 w-full cursor-pointer items-center border-b border-border',
                  selected ? 'bg-info-soft' : 'bg-surface hover:bg-bg',
                )}
              >
                {row.getAllCells().map((cell, i) => (
                  <div
                    key={cell.id}
                    role="cell"
                    className={cn(
                      'flex h-full items-center truncate px-3',
                      i === 0 && cn(STICKY, selected ? 'bg-info-soft' : 'bg-inherit'),
                    )}
                  >
                    <table.FlexRender cell={cell} />
                  </div>
                ))}
              </div>
            );
          })}
        </div>
      </div>
    </div>
  );
}
