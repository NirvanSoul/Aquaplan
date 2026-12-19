import { ChevronDown, ChevronRight } from 'lucide-react';
import { useEffect, useMemo, useRef, type KeyboardEvent } from 'react';
import { cn } from '../../shared/lib/cn';
import { flattenVisible, type OrgNode } from './buildOrgTree';

export interface OrgTreeProps {
  roots: OrgNode[];
  collapsed: ReadonlySet<string>;
  onToggle: (id: string) => void;
  selectedId: string | null;
  onSelect: (id: string) => void;
  focusedId: string | null;
  onFocusChange: (id: string) => void;
  label: string;
}

/** Treeview ARIA (patrón WAI-ARIA APG) con tabindex itinerante. */
export function OrgTree({
  roots,
  collapsed,
  onToggle,
  selectedId,
  onSelect,
  focusedId,
  onFocusChange,
  label,
}: OrgTreeProps) {
  const flat = useMemo(() => flattenVisible(roots, collapsed), [roots, collapsed]);
  const refs = useRef(new Map<string, HTMLElement>());
  const pendingFocus = useRef(false);
  const activeId = flat.some((f) => f.node.unit.id === focusedId)
    ? focusedId
    : (flat[0]?.node.unit.id ?? null);

  useEffect(() => {
    if (pendingFocus.current && activeId) {
      refs.current.get(activeId)?.focus();
      pendingFocus.current = false;
    }
  }, [activeId]);

  const move = (id: string) => {
    pendingFocus.current = true;
    onFocusChange(id);
  };

  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    if (e.altKey || e.ctrlKey || e.metaKey) return;
    const idx = flat.findIndex((f) => f.node.unit.id === activeId);
    const cur = flat[idx];
    if (!cur) return;
    const id = cur.node.unit.id;
    const hasKids = cur.node.children.length > 0;
    const open = hasKids && !collapsed.has(id);
    switch (e.key) {
      case 'ArrowDown':
        if (flat[idx + 1]) move(flat[idx + 1]!.node.unit.id);
        break;
      case 'ArrowUp':
        if (idx > 0) move(flat[idx - 1]!.node.unit.id);
        break;
      case 'Home':
        move(flat[0]!.node.unit.id);
        break;
      case 'End':
        move(flat[flat.length - 1]!.node.unit.id);
        break;
      case 'ArrowRight':
        if (hasKids && !open) onToggle(id);
        else if (open) move(cur.node.children[0]!.unit.id);
        break;
      case 'ArrowLeft':
        if (open) onToggle(id);
        else if (cur.parentId) move(cur.parentId);
        break;
      case 'Enter':
      case ' ':
        onSelect(id);
        break;
      default:
        return;
    }
    e.preventDefault();
  };

  return (
    <div role="tree" aria-label={label} onKeyDown={onKeyDown} className="space-y-0.5">
      {flat.map(({ node, level, posInSet, setSize }) => {
        const { unit } = node;
        const hasKids = node.children.length > 0;
        const expanded = hasKids ? !collapsed.has(unit.id) : undefined;
        return (
          <div
            key={unit.id}
            ref={(el) => {
              if (el) refs.current.set(unit.id, el);
              else refs.current.delete(unit.id);
            }}
            role="treeitem"
            aria-level={level}
            aria-posinset={posInSet}
            aria-setsize={setSize}
            aria-expanded={expanded}
            aria-selected={unit.id === selectedId}
            tabIndex={unit.id === activeId ? 0 : -1}
            onFocus={(e) => {
              if (e.target === e.currentTarget) onFocusChange(unit.id);
            }}
            onClick={() => {
              onFocusChange(unit.id);
              onSelect(unit.id);
            }}
            style={{ paddingLeft: `${(level - 1) * 1.25 + 0.25}rem` }}
            className={cn(
              'motion-color flex min-h-8 cursor-pointer items-center gap-1 rounded-sm pr-2',
              unit.id === selectedId ? 'bg-primary text-white' : 'hover:bg-info-soft',
            )}
          >
            {hasKids ? (
              <button
                type="button"
                tabIndex={-1}
                aria-label={expanded ? `Plegar ${unit.name}` : `Expandir ${unit.name}`}
                onClick={(e) => {
                  e.stopPropagation();
                  onToggle(unit.id);
                }}
                className="grid size-6 cursor-pointer place-items-center rounded-sm"
              >
                {expanded ? (
                  <ChevronDown aria-hidden="true" className="size-4" />
                ) : (
                  <ChevronRight aria-hidden="true" className="size-4" />
                )}
              </button>
            ) : (
              <span className="size-6" aria-hidden="true" />
            )}
            <span className="truncate">{unit.name}</span>
            <span
              className={cn(
                'ml-1 text-xs',
                unit.id === selectedId ? 'text-white/90' : 'text-muted',
              )}
            >
              {unit.kind}
            </span>
          </div>
        );
      })}
    </div>
  );
}
