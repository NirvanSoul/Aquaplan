import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';
import type { FormEvent } from 'react';
import { ApiError } from '../../shared/api/client';
import { describeMutationError } from '../../shared/api/errorMessages';
import { formatDate } from '../../shared/lib/dates';
import { Banner, Button, Dialog, DialogClose, DialogContent, Input, Label } from '../../shared/ui';
import { discardSchedule, SCHEDULES_KEY } from './api';
import type { ScheduleVersionSummary } from './types';

export function DiscardDialog({
  version,
  onOpenChange,
  onDone,
}: {
  version: ScheduleVersionSummary;
  onOpenChange: (open: boolean) => void;
  onDone: (message: string) => void;
}) {
  const qc = useQueryClient();
  const [reason, setReason] = useState('');
  const m = useMutation({
    mutationFn: () =>
      discardSchedule(version.id, {
        revision: version.revision,
        reason: reason.trim() || undefined,
      }),
    onSuccess: async () => {
      await qc.invalidateQueries({ queryKey: SCHEDULES_KEY });
      onDone(`Borrador «${version.label}» descartado.`);
    },
  });
  const conflict = m.error instanceof ApiError && m.error.code === 'revision_conflict';
  const submit = (e: FormEvent) => {
    e.preventDefault();
    if (!m.isPending) m.mutate();
  };
  return (
    <Dialog open onOpenChange={onOpenChange}>
      <DialogContent
        title="Descartar borrador"
        description={`Vas a descartar «${version.label}» (${version.unit.name}, desde ${formatDate(version.period_start)}). Un borrador descartado ya no se puede editar.`}
      >
        <form onSubmit={submit} className="space-y-4">
          <div>
            <Label htmlFor="dc-reason">Motivo (opcional)</Label>
            <Input
              id="dc-reason"
              value={reason}
              maxLength={500}
              onChange={(e) => setReason(e.target.value)}
            />
          </div>
          {m.error ? (
            <Banner
              tone="danger"
              className="rounded-md"
              action={
                conflict ? (
                  <Button
                    size="sm"
                    onClick={() => {
                      void qc.invalidateQueries({ queryKey: SCHEDULES_KEY });
                      onOpenChange(false);
                    }}
                  >
                    Recargar datos
                  </Button>
                ) : undefined
              }
            >
              <p className="font-medium">
                {conflict
                  ? 'Otra persona modificó este borrador. Recarga los datos antes de volver a intentarlo.'
                  : describeMutationError(m.error)}
              </p>
            </Banner>
          ) : null}
          <div className="flex justify-end gap-2">
            <DialogClose asChild>
              <Button>Cancelar</Button>
            </DialogClose>
            <Button type="submit" variant="danger" disabled={m.isPending}>
              {m.isPending ? 'Descartando…' : 'Descartar borrador'}
            </Button>
          </div>
        </form>
      </DialogContent>
    </Dialog>
  );
}
