import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, expect, it, vi } from 'vitest';
import { SkylineLaunchBar, SkylineProvider, type NativeVersion } from './Skyline';
import { SkylineServers } from './Screens';
import { useSkyline } from './context';
import { snapshotFixture } from '../../test/fixtures';
import { WelcomeWho } from '../welcome/WelcomeWho';

const tauri = vi.hoisted(() => ({
  invoke: vi.fn(),
  events: new Map<string, (event: { payload: unknown }) => void>(),
}));

vi.mock('@tauri-apps/api/core', () => ({ invoke: tauri.invoke }));
vi.mock('@tauri-apps/api/event', () => ({
  listen: vi.fn((name: string, handler: (event: { payload: unknown }) => void) => {
    tauri.events.set(name, handler);
    return Promise.resolve(() => { tauri.events.delete(name); });
  }),
}));
vi.mock('../../features/themes/Snow', () => ({ BarSnow: () => null }));

const version: NativeVersion = {
  id: '26.4', title: 'Minecraft 26.4', ready: false, installed: false,
  downloadable: true, singleplayerOnly: false, note: '',
};

function Account() {
  const { username } = useSkyline();
  return <p>{username}</p>;
}

function mount() {
  render(<SkylineProvider><Account /><SkylineLaunchBar snapshot={snapshotFixture()} /></SkylineProvider>);
}

beforeEach(() => {
  localStorage.clear();
  tauri.invoke.mockReset();
  tauri.events.clear();
});

it('shows the remembered account and version during cloud restore and catalog fetch', async () => {
  tauri.invoke.mockImplementation((command, args) => {
    if (command === 'skyline_status' && args?.cached) {
      return Promise.resolve({ username: 'Player', versions: [version] });
    }
    return new Promise(() => {});
  });
  mount();
  expect(await screen.findByText('Player')).toBeInTheDocument();
  expect(await screen.findByRole('button', { name: 'Download' })).toBeEnabled();
});

it('shows download bytes and time left, and sends Cancel to the native operation', async () => {
  let rejectDownload: (error: string) => void = () => {};
  tauri.invoke.mockImplementation((command) => {
    switch (command) {
      case 'skyline_status': return Promise.resolve({ username: 'Player', versions: [version] });
      case 'skyline_catalog': return Promise.resolve([version]);
      case 'skyline_install': return new Promise((_resolve, reject) => { rejectDownload = reject; });
      case 'skyline_cancel': rejectDownload('Operation cancelled.'); return Promise.resolve();
      default: return Promise.resolve({ instances: [] });
    }
  });
  mount();
  const download = await screen.findByRole('button', { name: 'Download' });
  await waitFor(() => expect(download).toBeEnabled());
  fireEvent.click(download);
  act(() => {
    tauri.events.get('skyline-operation-progress')?.({
      payload: { message: 'Downloading Rust client…', bytes: 5242880, total: 10485760, seconds: 8, step: null },
    });
  });
  expect(screen.getByText('50% · 5.0 of 10.0 MiB · About 8 sec left')).toBeInTheDocument();
  fireEvent.click(screen.getByRole('button', { name: 'Cancel' }));
  await waitFor(() => expect(screen.getByRole('button', { name: 'Download' })).toBeEnabled());
  expect(tauri.invoke).toHaveBeenCalledWith('skyline_cancel');
});

it('opens the selected game without a named installation or another session call', async () => {
  const installed = { ...version, installed: true, downloadable: false };
  tauri.invoke.mockImplementation((command) => {
    if (command === 'skyline_status') return Promise.resolve({ username: 'Player', versions: [installed] });
    if (command === 'skyline_catalog') return Promise.resolve([installed]);
    if (command === 'skyline_play') return new Promise(() => {});
    return Promise.resolve({ instances: [] });
  });
  mount();
  const play = await screen.findByRole('button', { name: 'Play' });
  const calls = tauri.invoke.mock.calls.length;
  fireEvent.click(play);
  expect(tauri.invoke.mock.calls.slice(calls)).toEqual([
    ['skyline_play', { version: '26.4', installation: null, server: undefined }],
  ]);
  expect(screen.getByRole('button', { name: 'Cancel' })).toBeEnabled();
});

it('saves the exact server name and joins from the add-server screen on a fresh setup', async () => {
  tauri.invoke.mockImplementation((command, args) => {
    if (command === 'skyline_status') return Promise.resolve({ username: 'SKYLINE', versions: [version] });
    if (command === 'skyline_catalog') return Promise.resolve([version]);
    if (command === 'skyline_data' && args.action === 'servers.add') {
      return Promise.resolve({ id: 'apple-profile' });
    }
    if (command === 'skyline_play') return Promise.resolve('Game is open.');
    return Promise.resolve({ instances: [], servers: [] });
  });
  render(<SkylineProvider><SkylineServers snapshot={snapshotFixture()} /></SkylineProvider>);
  fireEvent.click(await screen.findByRole('button', { name: 'Add a server' }));
  fireEvent.change(await screen.findByLabelText('Server name'), { target: { value: 'AppleMC' } });
  fireEvent.change(screen.getByLabelText('Server address'), { target: { value: 'play.applemc.fun' } });
  fireEvent.change(screen.getByLabelText('Name on this server'), { target: { value: 'Skyline' } });
  fireEvent.click(screen.getByRole('button', { name: 'Add server' }));
  const join = await screen.findByRole('button', { name: 'Prepare and join' });
  expect(tauri.invoke).toHaveBeenCalledWith('skyline_data', {
    action: 'servers.add',
    payload: { name: 'AppleMC', address: 'play.applemc.fun', description: '', nickname: 'Skyline' },
  });
  fireEvent.click(join);
  expect(tauri.invoke).toHaveBeenCalledWith('skyline_play', {
    version: '26.4', installation: null, server: 'apple-profile',
  });
});

it('signs in from the welcome screen with a verified email address', async () => {
  tauri.invoke.mockImplementation((command) => {
    if (command === 'skyline_status') return Promise.resolve({ username: null, versions: [version] });
    if (command === 'skyline_catalog') return Promise.resolve([version]);
    if (command === 'skyline_sign_in') return Promise.resolve('player');
    return Promise.resolve({ instances: [] });
  });
  const onNext = vi.fn();
  render(<SkylineProvider><WelcomeWho snapshot={snapshotFixture()} onNext={onNext} /></SkylineProvider>);
  const email = await screen.findByLabelText('Skyline username or email');
  fireEvent.change(email, { target: { value: 'player@example.invalid' } });
  fireEvent.change(screen.getByLabelText('Password'), { target: { value: 'fixture-password' } });
  fireEvent.click(screen.getByRole('button', { name: 'Sign in and continue' }));
  await waitFor(() => expect(onNext).toHaveBeenCalledOnce());
  expect(tauri.invoke).toHaveBeenCalledWith('skyline_sign_in', {
    username: 'player@example.invalid', password: 'fixture-password', captchaToken: undefined,
  });
});
