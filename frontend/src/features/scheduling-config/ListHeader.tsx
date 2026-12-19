import { Plus } from 'lucide-react';
import { Button } from '../../shared/ui';

export function ListHeader({
  title,
  canWrite,
  newLabel,
  onNew,
}: {
  title: string;
  canWrite: boolean;
  newLabel: string;
  onNew: () => void;
}) {
  return (
    <div className="mb-3 flex items-center justify-between gap-4">
      <h2 className="text-lg font-semibold text-primary">{title}</h2>
      {canWrite ? (
        <Button variant="primary" onClick={onNew}>
          <Plus aria-hidden="true" className="size-4" />
          {newLabel}
        </Button>
      ) : null}
    </div>
  );
}
