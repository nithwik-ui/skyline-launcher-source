import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { mockIPC } from '@tauri-apps/api/mocks';
import { describe, expect, it, vi } from 'vitest';
import { snapshotFixture } from '../../test/fixtures';
import { SkylineUpdatesSettings } from './UpdatesSettings';

vi.mock('./context', () => ({
  useSkyline: () => ({ versions: [], busy: false, error: null, refresh: vi.fn() }),
}));

function commands() {
  const seen: string[] = [];
  mockIPC((command) => {
    seen.push(command);
    if (command === 'get_app_snapshot') return snapshotFixture();
    return null;
  });
  return seen;
}

describe('Skyline update controls', () => {
  it('shows Store-managed updates without offering self-installation', () => {
    commands();
    const snapshot = snapshotFixture();
    render(
      <SkylineUpdatesSettings
        snapshot={{
          ...snapshot,
          update: { ...snapshot.update, configured: false, installKind: 'store' },
        }}
      />,
    );
    expect(screen.getByText(/Microsoft Store delivers updates/)).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Check for launcher updates' })).toBeNull();
  });

  it('explains an unconfigured feed and disables a check rather than claiming success', () => {
    commands();
    const snapshot = snapshotFixture();
    render(
      <SkylineUpdatesSettings
        snapshot={{ ...snapshot, update: { ...snapshot.update, configured: false } }}
      />,
    );
    expect(screen.getByRole('button', { name: 'Check for launcher updates' })).toBeDisabled();
    expect(screen.getByText(/signed update feed is being prepared/)).toBeInTheDocument();
  });

  it('sends a manual check through the real native command boundary', async () => {
    const seen = commands();
    const snapshot = snapshotFixture();
    render(
      <SkylineUpdatesSettings
        snapshot={{ ...snapshot, update: { ...snapshot.update, configured: true } }}
      />,
    );
    fireEvent.click(screen.getByRole('button', { name: 'Check for launcher updates' }));
    await waitFor(() => expect(seen).toContain('check_for_update'));
  });

  it('shows a download action for an offered release', async () => {
    const seen = commands();
    const snapshot = snapshotFixture();
    render(
      <SkylineUpdatesSettings
        snapshot={{
          ...snapshot,
          update: { ...snapshot.update, configured: true, phase: 'available', version: '1.0.1' },
        }}
      />,
    );
    fireEvent.click(screen.getByRole('button', { name: /download/i }));
    await waitFor(() => expect(seen).toContain('download_update'));
  });
});
