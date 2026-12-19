import * as RadixDialog from '@radix-ui/react-dialog';
import { X } from 'lucide-react';
import type { ReactNode } from 'react';
import { Button } from './Button';

export const Sheet = RadixDialog.Root;

/** Panel lateral derecho (misma semántica que Dialog: foco atrapado y restaurado, Esc cierra). */
export function SheetContent({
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
      <RadixDialog.Overlay className="motion-fade-in fixed inset-0 bg-primary/30" />
      <RadixDialog.Content className="motion-pop-in fixed top-0 right-0 flex h-full w-[min(34rem,100vw)] flex-col overflow-y-auto border-l border-border bg-surface p-5 shadow-pop">
        <div className="mb-3 flex items-start justify-between gap-4">
          <RadixDialog.Title className="text-lg font-semibold text-primary">
            {title}
          </RadixDialog.Title>
          <RadixDialog.Close asChild>
            <Button variant="ghost" size="icon" aria-label="Cerrar">
              <X aria-hidden="true" className="size-4" />
            </Button>
          </RadixDialog.Close>
        </div>
        <RadixDialog.Description className={description ? 'mb-3 text-muted' : 'sr-only'}>
          {description ?? title}
        </RadixDialog.Description>
        {children}
      </RadixDialog.Content>
    </RadixDialog.Portal>
  );
}
