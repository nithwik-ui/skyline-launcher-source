import { describe, expect, it } from 'vitest';
import { catalogProjects } from './contentCatalog';

describe('complete native content catalog', () => {
  it('makes older native projects searchable while retaining the live compatibility verdict', () => {
    const rows = catalogProjects('mod', '3dskinlayers', [
      { id: '3dskinlayers', title: '3D Skin Layers', support: 'Doesn’t run', reason: 'Wrong SDK' },
    ]);
    expect(rows).toHaveLength(1);
    expect(rows[0]?.support).toBe('Doesn’t run');
    expect(rows[0]?.reason).toBe('Wrong SDK');
  });
  it('does not turn cached registry entries into a promise of compatibility', () => {
    const rows = catalogProjects('mod', '', []);
    expect(rows.length).toBeGreaterThan(500);
    expect(rows.every((row) => row.support === 'Check build')).toBe(true);
    expect(new Set(rows.map((row) => row.id)).size).toBe(rows.length);
  });
  it('keeps categories separate and exposes no data pack tab', () => {
    expect(catalogProjects('resource', '', [])).toHaveLength(6);
    expect(catalogProjects('datapack', '', [])).toEqual([]);
    expect(catalogProjects('maps', '', [])).toEqual([]);
  });
});
