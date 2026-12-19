import type { FormEvent, ReactNode } from 'react';
import { Banner, Button, Dialog, DialogClose, DialogContent, Input, Label } from '../../shared/ui';
import { describeMutationError, fieldErrors } from '../../shared/api/errorMessages';

export interface FormDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  title: string;
  description?: string;
  submitLabel: string;
  danger?: boolean;
  pending: boolean;
  error: unknown;
  canSubmit?: boolean;
  onSubmit: () => void;
  children: ReactNode;
  reason: string;
  onReasonChange: (v: string) => void;
}

/** Diálogo de formulario con error del servidor junto al formulario y campo `reason` opcional. */
export function FormDialog(p: FormDialogProps) {
  const submit = (e: FormEvent) => {
    e.preventDefault();
    if (!p.pending && (p.canSubmit ?? true)) p.onSubmit();
  };
  const fields = fieldErrors(p.error);
  return (
    <Dialog open={p.open} onOpenChange={p.onOpenChange}>
      <DialogContent title={p.title} description={p.description}>
        <form onSubmit={submit} className="space-y-4">
          {p.children}
          <div>
            <Label htmlFor="mut-reason">Motivo (opcional)</Label>
            <Input
              id="mut-reason"
              value={p.reason}
              maxLength={500}
              onChange={(e) => p.onReasonChange(e.target.value)}
            />
          </div>
          {p.error ? (
            <Banner tone="danger" className="rounded-md">
              <p className="font-medium">{describeMutationError(p.error)}</p>
              {fields.length ? (
                <ul className="mt-1 list-disc pl-4 text-sm">
                  {fields.map((f) => (
                    <li key={f.field + f.message}>
                      {f.field}: {f.message}
                    </li>
                  ))}
                </ul>
              ) : null}
            </Banner>
          ) : null}
          <div className="flex justify-end gap-2">
            <DialogClose asChild>
              <Button>Cancelar</Button>
            </DialogClose>
            <Button
              type="submit"
              variant={p.danger ? 'danger' : 'primary'}
              disabled={p.pending || !(p.canSubmit ?? true)}
            >
              {p.pending ? 'Guardando…' : p.submitLabel}
            </Button>
          </div>
        </form>
      </DialogContent>
    </Dialog>
  );
}
