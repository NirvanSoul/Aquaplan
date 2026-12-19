import { describe, expect, it } from 'vitest';
import type { OrgUnit } from '../../shared/api/types';
import { buildOrgTree, flattenVisible } from './buildOrgTree';

const u = (id: string, name: string, parent_id: string | null, code = id): OrgUnit => ({
  id,
  code,
  name,
  kind: 'área',
  parent_id,
  valid_from: '2026-01-01',
  valid_to: null,
  revision: 1,
});

describe('buildOrgTree', () => {
  it('unidades con padre fuera de la lista son raíces visibles', () => {
    const roots = buildOrgTree([u('b', 'B', 'oculto'), u('c', 'C', 'b'), u('a', 'A', null)]);
    expect(roots.map((r) => r.unit.id)).toEqual(['a', 'b']);
    expect(roots[1]!.children.map((c) => c.unit.id)).toEqual(['c']);
  });

  it('orden estable: nombre (numérico), código e id, independiente del orden de entrada', () => {
    const list = [
      u('3', 'Unidad 10', null, 'X'),
      u('1', 'Unidad 2', null, 'B'),
      u('2', 'Unidad 2', null, 'A'),
    ];
    const a = buildOrgTree(list).map((r) => r.unit.id);
    const b = buildOrgTree([...list].reverse()).map((r) => r.unit.id);
    expect(a).toEqual(['2', '1', '3']);
    expect(b).toEqual(a);
  });

  it('flattenVisible respeta plegados y calcula nivel y posición', () => {
    const roots = buildOrgTree([u('r', 'R', null), u('h1', 'H1', 'r'), u('h2', 'H2', 'r')]);
    const open = flattenVisible(roots, new Set());
    expect(open.map((f) => [f.node.unit.id, f.level, f.posInSet, f.setSize])).toEqual([
      ['r', 1, 1, 1],
      ['h1', 2, 1, 2],
      ['h2', 2, 2, 2],
    ]);
    expect(flattenVisible(roots, new Set(['r'])).map((f) => f.node.unit.id)).toEqual(['r']);
  });

  it('un ciclo de datos no provoca recursión infinita en raíces propias', () => {
    const roots = buildOrgTree([u('a', 'A', 'a')]);
    expect(roots).toHaveLength(1);
  });
});
