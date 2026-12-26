import snapshot from '../../../../website/site/data/native-content.json';

export interface CatalogProject {
  id?: string;
  project?: string;
  slug?: string;
  title: string;
  summary?: string;
  author?: string;
  support?: string;
  reason?: string | null;
  built_for?: string;
  about?: string[];
  version?: string;
  file?: string;
}

const categories: Record<string, string> = {
  mod: 'Mods',
  resource: 'Resource packs',
  shader: 'Shaders',
  modpack: 'Modpacks',
};

/** Complete metadata for browsing; the native installer still validates each package. */
export function catalogProjects(
  kind: string,
  query: string,
  live: CatalogProject[],
): CatalogProject[] {
  const text = query.trim().toLocaleLowerCase();
  const rows = new Map<string, CatalogProject>();
  for (const item of snapshot.items) {
    if (
      item.type !== categories[kind] ||
      !`${item.name} ${item.description} ${item.author}`.toLocaleLowerCase().includes(text)
    )
      continue;
    rows.set(item.id, {
      id: item.id,
      title: item.name,
      summary: item.description,
      author: item.author,
      // A snapshot is not a live compatibility decision for the selected game.
      support: 'Check build',
      reason: 'Check compatibility with your selected Rust build before installing.',
      about: [item.compatibility, ...item.warnings],
    });
  }
  for (const item of live) {
    const id = item.id ?? item.project ?? item.slug;
    if (id) rows.set(id, item);
  }
  return [...rows.values()].sort((left, right) => left.title.localeCompare(right.title));
}
