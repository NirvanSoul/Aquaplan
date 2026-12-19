/** Etiquetas de presentación de roles (no es regla de negocio; los permisos los decide el servidor). */
export const ROLE_LABELS: Record<string, string> = {
  planning: 'Planificación',
  direction: 'Dirección',
  supervisor: 'Supervisión',
  agent: 'Gestor',
  admin: 'Administración',
};

export function roleLabel(code: string): string {
  return ROLE_LABELS[code] ?? code;
}
