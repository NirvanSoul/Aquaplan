import { describe, expect, it } from 'vitest';
import { ApiError } from './client';
import { describeMutationError } from './errorMessages';

const err = (status: number, code: string, message = 'msg servidor') =>
  new ApiError({ status, code, message, correlationId: 'c1' });

describe('describeMutationError', () => {
  it('409 revision_conflict pide recargar', () => {
    expect(describeMutationError(err(409, 'revision_conflict'))).toMatch(/Otra persona modificó/);
  });
  it('409 hierarchy_cycle y future_change_scheduled muestran el mensaje del servidor', () => {
    expect(describeMutationError(err(409, 'hierarchy_cycle', 'Crearía un ciclo.'))).toBe(
      'Crearía un ciclo.',
    );
    expect(
      describeMutationError(err(409, 'future_change_scheduled', 'Hay un cambio futuro el 01/02.')),
    ).toBe('Hay un cambio futuro el 01/02.');
  });
  it('409 has_active_children explica y añade el mensaje del servidor', () => {
    const m = describeMutationError(err(409, 'has_active_children', 'Tiene 2 equipos.'));
    expect(m).toMatch(/subunidades o equipos vigentes/);
    expect(m).toMatch(/Tiene 2 equipos\./);
  });
  it('already_archived y method_not_allowed tienen texto propio', () => {
    expect(describeMutationError(err(409, 'already_archived'))).toMatch(/ya estaba archivado/);
    expect(describeMutationError(err(405, 'method_not_allowed'))).toMatch(/no permitida/);
  });
  it('403 y errores desconocidos', () => {
    expect(describeMutationError(err(403, 'forbidden', 'Sin permiso.'))).toMatch(
      /No tienes permiso/,
    );
    expect(describeMutationError(new Error('x'))).toMatch(/inesperado/);
  });
});
