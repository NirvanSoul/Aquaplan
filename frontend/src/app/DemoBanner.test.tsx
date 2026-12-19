import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { DemoBanner } from './DemoBanner';

describe('DemoBanner', () => {
  it('muestra el texto permanente de entorno de demostración', () => {
    render(<DemoBanner />);
    expect(screen.getByText('Entorno de demostración · datos sintéticos')).toBeVisible();
  });
});
