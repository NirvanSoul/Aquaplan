import { RotateCw } from 'lucide-react';
import { useId } from 'react';
import type { ReactNode } from 'react';
import { ApiError } from '../../shared/api/client';
import { describeMutationError, fieldErrors } from '../../shared/api/errorMessages';
import { Banner, Button, Input, Label } from '../../shared/ui';

export interface ControlProps {
  id: string;
  'aria-invalid'?: true;
  'aria-describedby'?: string;
}

/** Etiqueta + control + pista + error asociados por aria-describedby. */
export function Field({
  label,
  hint,
  error,
  children,
  className,
}: {
  label: string;
  hint?: ReactNode;
  error?: string | null;
  children: (p: ControlProps) => ReactNode;
  className?: string;
}) {
  const id = useId();
  const hintId = `${id}-hint`;
  const errId = `${id}-err`;
  const describedBy = [hint ? hintId : null, error ? errId : null].filter(Boolean).join(' ');
  return (
    <div className={className}>
      <Label htmlFor={id}>{label}</Label>
      {children({
        id,
        ...(error ? { 'aria-invalid': true as const } : {}),
        ...(describedBy ? { 'aria-describedby': describedBy } : {}),
      })}
      {hint ? (
        <p id={hintId} className="mt-1 text-sm text-muted">
          {hint}
        </p>
      ) : null}
      {error ? (
        <p id={errId} className="mt-1 text-sm font-medium text-danger-text">
          {error}
        </p>
      ) : null}
    </div>
  );
}

/** Errores 400 del servidor indexados por nombre de campo; `rest` son los que no tienen control. */
export function serverFieldErrors(error: unknown, known: (name: string) => boolean) {
  const all = fieldErrors(error);
  const byField: Record<string, string> = {};
  const rest: { field: string; message: string }[] = [];
  for (const f of all) {
    if (known(f.field)) byField[f.field] = f.message;
    else rest.push(f);
  }
  return { byField, rest };
}

/** Error de guardado: 409 revision_conflict con aviso de recarga; si no, mensaje y campos sin control. */
export function SaveError({
  error,
  onReload,
  rest,
}: {
  error: unknown;
  onReload: () => void;
  rest?: { field: string; message: string }[];
}) {
  if (!error) return null;
  const conflict = error instanceof ApiError && error.code === 'revision_conflict';
  return (
    <Banner
      tone="danger"
      className="rounded-md"
      action={
        conflict ? (
          <Button size="sm" onClick={onReload}>
            <RotateCw aria-hidden="true" className="size-4" />
            Recargar datos
          </Button>
        ) : undefined
      }
    >
      <p className="font-medium">
        {conflict
          ? 'Otra persona modificó este elemento. Recarga los datos y vuelve a aplicar tus cambios; tus valores actuales no se han guardado.'
          : describeMutationError(error)}
      </p>
      {rest?.length ? (
        <ul className="mt-1 list-disc pl-4 text-sm">
          {rest.map((f) => (
            <li key={f.field + f.message}>
              {f.field}: {f.message}
            </li>
          ))}
        </ul>
      ) : null}
    </Banner>
  );
}

export function ReasonField({ value, onChange }: { value: string; onChange: (v: string) => void }) {
  return (
    <Field label="Motivo (opcional)">
      {(p) => (
        <Input {...p} value={value} maxLength={500} onChange={(e) => onChange(e.target.value)} />
      )}
    </Field>
  );
}

export function Checkbox({
  label,
  checked,
  onChange,
  hint,
}: {
  label: string;
  checked: boolean;
  onChange: (v: boolean) => void;
  hint?: string;
}) {
  return (
    <label className="flex cursor-pointer items-start gap-2">
      <input
        type="checkbox"
        className="mt-1 size-4"
        checked={checked}
        onChange={(e) => onChange(e.target.checked)}
      />
      <span>
        <span className="font-medium">{label}</span>
        {hint ? <span className="block text-sm text-muted">{hint}</span> : null}
      </span>
    </label>
  );
}

/** Contenedor del formulario inline: fieldset deshabilitado en solo lectura. */
export function EditorPanel({
  title,
  readOnly,
  children,
  onSubmit,
  onCancel,
  pending,
  canSubmit = true,
  headingRef,
}: {
  title: string;
  readOnly: boolean;
  children: ReactNode;
  onSubmit: () => void;
  onCancel: () => void;
  pending: boolean;
  canSubmit?: boolean;
  headingRef?: React.Ref<HTMLHeadingElement>;
}) {
  return (
    <form
      aria-label={title}
      noValidate
      className="mb-4 space-y-4 rounded-md border border-border-strong bg-surface p-4"
      onSubmit={(e) => {
        e.preventDefault();
        if (!readOnly && !pending && canSubmit) onSubmit();
      }}
    >
      <h3 ref={headingRef} tabIndex={-1} className="text-base font-semibold text-primary">
        {title}
      </h3>
      {readOnly ? (
        <p className="text-sm text-muted">
          Solo lectura: no tienes permiso para modificar catálogos.
        </p>
      ) : null}
      <fieldset disabled={readOnly} className="m-0 min-w-0 space-y-4 border-0 p-0">
        {children}
      </fieldset>
      <div className="flex justify-end gap-2">
        <Button onClick={onCancel}>{readOnly ? 'Cerrar' : 'Cancelar'}</Button>
        {readOnly ? null : (
          <Button type="submit" variant="primary" disabled={pending || !canSubmit}>
            {pending ? 'Guardando…' : 'Guardar'}
          </Button>
        )}
      </div>
    </form>
  );
}
