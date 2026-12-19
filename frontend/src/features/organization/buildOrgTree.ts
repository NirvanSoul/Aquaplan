import type { OrgUnit } from '../../shared/api/types';

export interface OrgNode {
  unit: OrgUnit;
  children: OrgNode[];
}
export interface FlatNode {
  node: OrgNode;
  level: number; // 1 = raíz
  posInSet: number;
  setSize: number;
  parentId: string | null;
}

const collator = new Intl.Collator('es', { sensitivity: 'base', numeric: true });
const byOrder = (a: OrgNode, b: OrgNode) =>
  collator.compare(a.unit.name, b.unit.name) ||
  collator.compare(a.unit.code, b.unit.code) ||
  (a.unit.id < b.unit.id ? -1 : a.unit.id > b.unit.id ? 1 : 0);

/**
 * Construye el bosque desde la lista plana. Una unidad cuyo parent_id es null o no está en la
 * lista (fuera del ámbito del usuario) es raíz visible. Orden estable: nombre, código, id.
 */
export function buildOrgTree(units: OrgUnit[]): OrgNode[] {
  const nodes = new Map<string, OrgNode>();
  for (const unit of units) nodes.set(unit.id, { unit, children: [] });
  const roots: OrgNode[] = [];
  for (const node of nodes.values()) {
    const parent = node.unit.parent_id ? nodes.get(node.unit.parent_id) : undefined;
    if (parent && parent !== node) parent.children.push(node);
    else roots.push(node);
  }
  const sortRec = (list: OrgNode[]) => {
    list.sort(byOrder);
    list.forEach((n) => sortRec(n.children));
  };
  sortRec(roots);
  return roots;
}

/** Nodos visibles en orden de pantalla, respetando los plegados. */
export function flattenVisible(roots: OrgNode[], collapsed: ReadonlySet<string>): FlatNode[] {
  const out: FlatNode[] = [];
  const walk = (list: OrgNode[], level: number, parentId: string | null) => {
    list.forEach((node, i) => {
      out.push({ node, level, posInSet: i + 1, setSize: list.length, parentId });
      if (node.children.length && !collapsed.has(node.unit.id)) {
        walk(node.children, level + 1, node.unit.id);
      }
    });
  };
  walk(roots, 1, null);
  return out;
}
