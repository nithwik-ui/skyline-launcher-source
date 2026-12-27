import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { mockIPC } from '@tauri-apps/api/mocks';
import { afterEach, expect, it, vi } from 'vitest';
import { useTheme } from '../../app/useTheme';
import type { AppSnapshot } from '../../lib/contracts';
import { setLanguage } from '../../lib/strings';
import { useLanguage } from '../../lib/useLanguage';
import { snapshotFixture } from '../../test/fixtures';
import { SkylineSettings } from './Settings';

vi.mock('./context', () => ({ useSkyline: () => ({}) }));

function Settings({ snapshot }: { snapshot: AppSnapshot }) {
  useTheme(snapshot.settings.theme, snapshot.settings.appearance);
  useLanguage(snapshot.settings.language);
  return <SkylineSettings snapshot={snapshot} section="general" onSection={vi.fn()} />;
}

afterEach(() => {
  setLanguage('en');
  delete document.documentElement.dataset.theme;
});

it('writes theme changes through desktop IPC and applies the saved theme', async () => {
  const save = vi.fn();
  const snapshot = snapshotFixture();
  mockIPC((command, args) => {
    if (command === 'set_app_settings') save(args);
    return snapshot;
  });
  const { rerender } = render(<Settings snapshot={snapshot} />);
  fireEvent.click(screen.getByRole('radio', { name: 'Dark' }));
  await waitFor(() =>
    expect(save).toHaveBeenCalledWith(
      expect.objectContaining({ request: expect.objectContaining({ payload: { theme: 'dark' } }) }),
    ),
  );
  rerender(
    <Settings snapshot={{ ...snapshot, settings: { ...snapshot.settings, theme: 'dark' } }} />,
  );
  await waitFor(() => expect(document.documentElement).toHaveAttribute('data-theme', 'dark'));
  expect(screen.getByRole('radio', { name: 'Dark' })).toBeChecked();
});

it('uses the selected language for the Settings title and the visible controls', async () => {
  const save = vi.fn();
  const snapshot = snapshotFixture();
  mockIPC((command, args) => {
    if (command === 'set_app_settings') save(args);
    return snapshot;
  });
  const { rerender } = render(<Settings snapshot={snapshot} />);
  fireEvent.change(screen.getByLabelText('Language'), { target: { value: 'fr' } });
  await waitFor(() =>
    expect(save).toHaveBeenCalledWith(
      expect.objectContaining({
        request: expect.objectContaining({ payload: { language: 'fr' } }),
      }),
    ),
  );
  rerender(
    <Settings snapshot={{ ...snapshot, settings: { ...snapshot.settings, language: 'fr' } }} />,
  );
  expect(await screen.findByRole('heading', { name: 'Paramètres' })).toBeVisible();
  expect(screen.getByLabelText('Langue')).toHaveValue('fr');
  expect(screen.getByRole('radio', { name: 'Sombre' })).toBeVisible();
});
