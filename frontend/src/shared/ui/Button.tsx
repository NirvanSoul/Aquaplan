import { Slot } from '@radix-ui/react-slot';
import type { ButtonHTMLAttributes } from 'react';
import { cn } from '../lib/cn';

type Variant = 'primary' | 'secondary' | 'ghost' | 'danger';
type Size = 'md' | 'sm' | 'icon';

const variants: Record<Variant, string> = {
  primary: 'bg-primary text-white hover:bg-[#10304c] border border-primary',
  secondary: 'bg-surface text-text border border-border-strong hover:bg-bg',
  ghost: 'bg-transparent text-text border border-transparent hover:bg-info-soft',
  danger: 'bg-danger-text text-white border border-danger-text hover:bg-[#a91818]',
};
const sizes: Record<Size, string> = {
  md: 'h-9 px-4',
  sm: 'h-8 px-3',
  icon: 'h-9 w-9 justify-center',
};

export interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: Variant;
  size?: Size;
  asChild?: boolean;
}

export function Button({
  variant = 'secondary',
  size = 'md',
  asChild,
  className,
  type = 'button',
  ...props
}: ButtonProps) {
  const Comp = asChild ? Slot : 'button';
  return (
    <Comp
      type={asChild ? undefined : type}
      className={cn(
        'motion-color inline-flex cursor-pointer items-center gap-2 rounded-md font-medium',
        'disabled:cursor-not-allowed disabled:opacity-60',
        variants[variant],
        sizes[size],
        className,
      )}
      {...props}
    />
  );
}
