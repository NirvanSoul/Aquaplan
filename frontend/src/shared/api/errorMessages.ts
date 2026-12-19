import { ApiError } from './client';

/** Mensaje mostrable para un fallo de mutación; el `message` del servidor tiene prioridad salvo casos con texto fijo. */
export function describeMutationError(error: unknown): string {
  if (!(error instanceof ApiError)) return 'Se ha producido un error inesperado.';
  switch (error.code) {
    case 'revision_conflict':
      return 'Otra persona modificó esta unidad. Recarga los datos antes de volver a intentarlo.';
    case 'has_active_children':
      return `No se puede archivar: aún tiene subunidades o equipos vigentes en esa fecha. ${error.message}`.trim();
    case 'hierarchy_cycle':
    case 'future_change_scheduled':
    case 'overlapping_validity':
    case 'duplicate_code':
      return error.message;
    case 'already_archived':
      return 'Este elemento ya estaba archivado.';
    case 'method_not_allowed':
      return 'Operación no permitida.';
    case 'csrf_header_missing':
      return 'La petición fue rechazada por seguridad. Recarga la página.';
    default:
      if (error.status === 403)
        return `No tienes permiso para esta acción. ${error.message}`.trim();
      return error.message;
  }
}

/** Errores por campo del contrato (400), listos para mostrar junto al formulario. */
export function fieldErrors(error: unknown): { field: string; message: string }[] {
  return error instanceof ApiError
    ? error.fields.map((f) => ({ field: f.field, message: f.message }))
    : [];
}
