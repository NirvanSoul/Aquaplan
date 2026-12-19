import * as RadixDialog from '@radix-ui/react-dialog';
import { X } from 'lucide-react';
import type { ReactNode } from 'react';
import { Button } from './Button';

export const Dialog = RadixDialog.Root;
export const DialogTrigger = RadixDialog.Trigger;
export const DialogClose = RadixDialog.Close;

export function DialogContent({
  title,
  description,
  children,
}: {
  title: string;
  description?: string;
  children: ReactNode;
}) {
  return (
    <RadixDialog.Portal>
      <RadixDialog.Overlay className="motion-fade-in fixed inset-0 bg-primary/40" />
      <RadixDialog.Content className="motion-pop-in fixed top-1/2 left-1/2 w-[min(32rem,calc(100vw-2rem))] -translate-x-1/2 -translate-y-1/2 rounded-md border border-border bg-surface p-6 shadow-pop">
        <div className="mb-4 flex items-start justify-between gap-4">
          <RadixDialog.Title className="text-lg font-semibold text-primary">
            {title}
          </RadixDialog.Title>
          <RadixDialog.Close asChild>
            <Button variant="ghost" size="icon" aria-label="Cerrar">
              <X aria-hidden="true" className="size-4" />
            </Button>
          </RadixDialog.Close>
        </div>
        {description ? (
          <RadixDialog.Description className="mb-4 text-muted">
            {description}
          </RadixDialog.Description>
        ) : (
          <RadixDialog.Description className="sr-only">{title}</RadixDialog.Description>
        )}
        {children}
      </RadixDialog.Content>
    </RadixDialog.Portal>
  );
}
