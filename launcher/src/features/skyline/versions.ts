import type { NativeVersion } from './Skyline';

/** A game version can have several independently signed native builds. */
export function minecraftVersion(version: Pick<NativeVersion, 'id' | 'title'>): string | null {
  if (/^\d+(?:\.\d+){1,3}$/.test(version.id)) return version.id;
  return /^Minecraft (\d+(?:\.\d+){1,3})(?:\s|$)/.exec(version.title)?.[1] ?? null;
}

export function versionLabel(version: Pick<NativeVersion, 'id' | 'title'>): string {
  const game = minecraftVersion(version);
  return game ? `Minecraft ${game}` : version.title;
}

export function defaultBuilds(versions: NativeVersion[], selected = ''): NativeVersion[] {
  const groups = new Map<string, NativeVersion[]>();
  for (const version of versions) {
    const key = minecraftVersion(version) ?? version.id;
    const group = groups.get(key) ?? [];
    group.push(version);
    groups.set(key, group);
  }
  const rank = (version: NativeVersion) =>
    (version.ready ? 100 : version.installed ? 50 : version.downloadable ? 10 : 0) +
    (minecraftVersion(version) === version.id ? 1 : 0);
  return [...groups.values()]
    .map(
      (group) =>
        group.find((version) => version.id === selected) ??
        [...group].sort((left, right) => rank(right) - rank(left))[0],
    )
    .filter((version): version is NativeVersion => version !== undefined)
    .sort((left, right) =>
      (minecraftVersion(right) ?? right.id).localeCompare(minecraftVersion(left) ?? left.id, 'en', {
        numeric: true,
      }),
    );
}
