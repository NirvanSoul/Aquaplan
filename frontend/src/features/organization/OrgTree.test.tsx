import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useState } from 'react';
import { describe, expect, it } from 'vitest';
import type { OrgUnit } from '../../shared/api/types';
import { buildOrgTree } from './buildOrgTree';
import { OrgTree } from './OrgTree';

const u = (id: string, name: string, parent_id: string | null): OrgUnit => ({
  id,
  code: id,
  name,
  kind: 'área',
  parent_id,
  valid_from: '2026-01-01',
  valid_to: null,
  revision: 1,
});
const units = [
  u('r', 'Raíz', null),
  u('a', 'Alfa', 'r'),
  u('b', 'Beta', 'r'),
  u('z', 'Zeta', null),
];

function Harness() {
  const [collapsed, setCollapsed] = useState<ReadonlySet<string>>(new Set());
  const [sel, setSel] = useState<string | null>(null);
  const [foc, setFoc] = useState<string | null>(null);
  return (
    <OrgTree
      label="Unidades"
      roots={buildOrgTree(units)}
      collapsed={collapsed}
      onToggle={(id) =>
        setCollapsed((p) => {
          const n = new Set(p);
          if (!n.delete(id)) n.add(id);
          return n;
        })
      }
      selectedId={sel}
      onSelect={setSel}
      focusedId={foc}
      onFocusChange={setFoc}
    />
  );
}

describe('OrgTree (teclado)', () => {
  it('roles ARIA y tabindex itinerante', () => {
    render(<Harness />);
    expect(screen.getByRole('tree', { name: 'Unidades' })).toBeInTheDocument();
    const items = screen.getAllByRole('treeitem');
    expect(items).toHaveLength(4);
    expect(items[0]).toHaveAttribute('aria-expanded', 'true');
    expect(items[1]).toHaveAttribute('aria-level', '2');
    expect(items.filter((i) => i.tabIndex === 0)).toHaveLength(1);
  });

  it('flechas, Home/End, plegar/expandir y selección con Enter', async () => {
    const user = userEvent.setup();
    render(<Harness />);
    await user.tab();
    expect(screen.getByRole('treeitem', { name: /Raíz/ })).toHaveFocus();
    await user.keyboard('{ArrowDown}');
    expect(screen.getByRole('treeitem', { name: /Alfa/ })).toHaveFocus();
    await user.keyboard('{ArrowLeft}');
    expect(screen.getByRole('treeitem', { name: /Raíz/ })).toHaveFocus();
    await user.keyboard('{ArrowLeft}');
    expect(screen.getByRole('treeitem', { name: /Raíz/ })).toHaveAttribute(
      'aria-expanded',
      'false',
    );
    expect(screen.queryByRole('treeitem', { name: /Alfa/ })).toBeNull();
    await user.keyboard('{ArrowRight}');
    expect(screen.getByRole('treeitem', { name: /Alfa/ })).toBeInTheDocument();
    await user.keyboard('{End}');
    expect(screen.getByRole('treeitem', { name: /Zeta/ })).toHaveFocus();
    await user.keyboard('{Home}');
    expect(screen.getByRole('treeitem', { name: /Raíz/ })).toHaveFocus();
    await user.keyboard('{Enter}');
    expect(screen.getByRole('treeitem', { name: /Raíz/ })).toHaveAttribute('aria-selected', 'true');
  });
});
