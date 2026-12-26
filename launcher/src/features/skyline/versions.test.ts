import { describe, expect, it } from 'vitest';
import type { NativeVersion } from './Skyline';
import { defaultBuilds, minecraftVersion, versionLabel } from './versions';
const build = (id: string, title: string, ready = false, installed = ready): NativeVersion => ({
  id,
  title,
  ready,
  installed,
  downloadable: true,
  singleplayerOnly: false,
  note: '',
});
describe('Minecraft versions and native build selection', () => {
  it('groups reference and nightly builds without losing the selected native artifact', () => {
    const local = build('26.3', 'Minecraft 26.3', true);
    const older = build('older', 'Minecraft 26.3 · Nightly 2026-12-13', true);
    const latest = build('latest', 'Minecraft 26.3 · Nightly 2026-12-20');
    const newer = build('newer', 'Minecraft 26.4.1 · Nightly 2026-12-25');
    const rows = [local, older, latest, newer];
    expect(defaultBuilds(rows).map((value) => value.id)).toEqual(['newer', '26.3']);
    expect(defaultBuilds(rows, 'older').map((value) => value.id)).toEqual(['newer', 'older']);
    expect(rows).toHaveLength(4);
  });
  it('prefers prepared/installed builds and compares version components numerically', () => {
    expect(
      defaultBuilds([
        build('a', 'Minecraft 26.9 · A'),
        build('b', 'Minecraft 26.9 · B', false, true),
        build('c', 'Minecraft 26.10 · C'),
      ]).map((value) => value.id),
    ).toEqual(['c', 'b']);
  });
  it('does not interpret a nightly date as a Minecraft version', () => {
    expect(minecraftVersion(build('nightly-2026-12-25', 'Nightly 2026-12-25'))).toBeNull();
    expect(versionLabel(build('nightly', 'Minecraft 26.4.1 · Nightly'))).toBe('Minecraft 26.4.1');
  });
});
