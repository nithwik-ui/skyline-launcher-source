import { useCallback, useEffect, useRef, useState, type ComponentProps } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { Button } from '../../components/Button';
import { Icon, type IconName } from '../../components/Icon';
import { Notice } from '../../components/Notice';
import { Screen } from '../../components/Screen';
import forms from '../../components/forms.module.css';
import { useSkyline } from './context';
import { data, problem } from './api';
import { SkylineWorlds } from './Screens';
import styles from './Skyline.module.css';
import { catalogProjects, type CatalogProject as Project } from './contentCatalog';

type Tab = 'mod' | 'resource' | 'shader' | 'modpack' | 'maps' | 'installed';
const tabs: [Tab, string][] = [
  ['mod', 'Mods'],
  ['resource', 'Resource packs'],
  ['shader', 'Shaders'],
  ['modpack', 'Modpacks'],
  ['maps', 'Maps'],
  ['installed', 'Installed'],
];
const tabIcons: Record<Tab, IconName> = {
  mod: 'mods',
  resource: 'palette',
  shader: 'sun',
  modpack: 'layers',
  maps: 'map',
  installed: 'check',
};
export function SkylineMods(props: ComponentProps<typeof import('../mods/ModsView').ModsView>) {
  const skyline = useSkyline();
  const [tab, setTab] = useState<Tab>('mod'),
    [trust, setTrust] = useState(false),
    [backups, setBackups] = useState(true),
    [query, setQuery] = useState(''),
    [search, setSearch] = useState(''),
    [rows, setRows] = useState<Project[]>([]),
    [visible, setVisible] = useState(24),
    [error, setError] = useState<string | null>(null),
    [message, setMessage] = useState<string | null>(null),
    [busy, setBusy] = useState(false);
  const request = useRef(0);
  const call = useCallback(
    (action: string, project: string | null = null) =>
      invoke<unknown>('skyline_mods', {
        action,
        kind: tab === 'installed' || tab === 'maps' ? 'mod' : tab,
        query: search,
        project,
        installation: action === 'search' ? null : skyline.installation,
        version: action === 'search' ? null : skyline.selected,
      }),
    [tab, search, skyline.installation, skyline.selected],
  );
  const load = useCallback(async () => {
    if (tab === 'maps') return;
    if (tab === 'installed' && !skyline.installation) {
      setRows([]);
      return;
    }
    setBusy(true);
    const current = ++request.current;
    setError(null);
    try {
      const result = await call(tab === 'installed' ? 'installed' : 'search');
      if (current !== request.current) return;
      const live = Array.isArray(result) ? (result as Project[]) : [];
      setRows(tab === 'installed' ? live : catalogProjects(tab, search, live));
      setVisible(24);
    } catch (error) {
      if (current !== request.current) return;
      setError(problem(error));
      setRows(tab === 'installed' ? [] : catalogProjects(tab, search, []));
      setVisible(24);
    } finally {
      if (current === request.current) setBusy(false);
    }
  }, [tab, search, skyline.installation, call]);
  useEffect(() => {
    const timer = setTimeout(() => {
      void load();
    }, 0);
    return () => {
      clearTimeout(timer);
    };
  }, [load]);
  const install = async (project: Project, action = 'install') => {
    setBusy(true);
    skyline.setContentBusy(true);
    setError(null);
    setMessage(null);
    try {
      const key = project.id ?? project.project ?? project.slug ?? '';
      let result: unknown;
      if (tab === 'modpack' && action === 'install') {
        const created = await skyline.createInstallation(project.title, 'chest');
        if (created === null) return;
        try {
          result = await invoke('skyline_mods', {
            action: 'install',
            kind: 'modpack',
            query: '',
            project: key,
            installation: created.id,
            version: created.version,
          });
        } catch (error) {
          await data('instances.delete', { id: created.id });
          await skyline.refresh();
          throw error;
        }
      } else {
        result = await call(action, key);
      }
      setMessage(
        `${project.title}: ${action === 'remove' ? 'removed' : action === 'enable' ? 'enabled' : action === 'disable' ? 'disabled' : 'installed'}. Content changes are used on the next game launch.`,
      );
      if (tab === 'installed') await load();
      if (result && typeof result === 'object' && 'heldOff' in result) {
        setMessage(
          `${project.title} installed in its own Skyline profile. Some native components remain disabled until their matching SDK build is approved.`,
        );
      }
      if (result && typeof result === 'object' && 'requiresNativeBuild' in result) {
        setMessage(
          'Content changed. Build this installation’s native mods below, or select Use base client, before playing.',
        );
      }
    } catch (error) {
      setError(problem(error));
    } finally {
      setBusy(false);
      skyline.setContentBusy(false);
    }
  };
  const buildNative = async (reset = false) => {
    if (!skyline.installation) return;
    setBusy(true);
    skyline.setContentBusy(true);
    setError(null);
    setMessage('Building the selected installation with its matching native SDK…');
    try {
      setMessage(
        await invoke<string>('skyline_native_build', {
          installation: skyline.installation,
          version: skyline.selected,
          trust,
          backups,
          reset,
        }),
      );
    } catch (error) {
      setError(problem(error));
    } finally {
      setBusy(false);
      skyline.setContentBusy(false);
    }
  };
  return (
    <Screen
      title="Mods"
      actions={
        <label className={styles.pick}>
          Native installation
          <select
            className={forms.select}
            value={skyline.installation ?? ''}
            onChange={(e) => {
              const instance = skyline.instances.find((i) => i.id === e.target.value);
              if (instance) skyline.chooseInstallation(instance);
            }}
          >
            <option value="">Choose an installation</option>
            {skyline.instances.map((instance) => (
              <option key={instance.id} value={instance.id}>
                {instance.name}
              </option>
            ))}
          </select>
        </label>
      }
    >
      <div className={styles.contentTabs} role="tablist" aria-label="Content categories">
        {tabs.map(([id, label]) => (
          <button
            type="button"
            role="tab"
            aria-selected={tab === id}
            key={id}
            onClick={() => {
              setTab(id);
            }}
          >
            <Icon name={tabIcons[id]} size={24} />
            {label}
          </button>
        ))}
      </div>
      {tab === 'maps' ? (
        <SkylineWorlds snapshot={props.snapshot} />
      ) : (
        <>
          <form
            className={styles.actions}
            onSubmit={(e) => {
              e.preventDefault();
              if (search === query) void load();
              else setSearch(query);
            }}
          >
            <input
              className={forms.input}
              type="search"
              aria-label="Search Horizon content"
              placeholder="Name or description in Horizon’s catalog"
              value={query}
              onChange={(e) => {
                setQuery(e.target.value);
              }}
            />
            <Button type="submit" disabled={busy}>
              Find
            </Button>
          </form>
          <Notice tone="info">
            <strong>Content is added to the installation you choose.</strong>
            <p>Select an installation, find a compatible mod or pack, then press Install.</p>
          </Notice>
          {tab === 'installed' && !skyline.installation && (
            <Notice tone="info">
              Create or choose a native installation to see its installed content.
            </Notice>
          )}
          <div className={styles.catalogGrid}>
            {rows.slice(0, visible).map((project, index) => (
              <article className={styles.intro} key={project.id ?? project.project ?? index}>
                <div className={styles.versionHead}>
                  <h3>{project.title}</h3>
                  {project.support && <span className={styles.chip}>{project.support}</span>}
                </div>
                <p>{project.summary}</p>
                <p className={styles.muted}>
                  {project.author}
                  {project.built_for ? ` · ${project.built_for}` : ''}
                  {project.version ? ` · ${project.version}` : ''}
                </p>
                {project.reason && <p>{project.reason}</p>}
                {project.about && (
                  <details>
                    <summary>Compatibility and permissions</summary>
                    <ul className={styles.checkList}>
                      {project.about.map((line) => (
                        <li key={line}>{line}</li>
                      ))}
                    </ul>
                  </details>
                )}
                <div className={styles.actions}>
                  <Button
                    variant="primary"
                    disabled={
                      busy ||
                      (!skyline.installation && tab !== 'modpack') ||
                      !skyline.versions.find((version) => version.id === skyline.selected)?.ready ||
                      project.support === 'Doesn’t run' ||
                      project.support === "Doesn't run" ||
                      skyline.busy
                    }
                    onClick={() => {
                      void install(project, tab === 'installed' ? 'remove' : 'install');
                    }}
                  >
                    {tab === 'installed' ? 'Remove' : 'Install'}
                  </Button>
                  {tab === 'installed' && (
                    <>
                      <Button
                        disabled={busy || skyline.busy}
                        onClick={() => {
                          void install(project, 'enable');
                        }}
                      >
                        Enable
                      </Button>
                      <Button
                        disabled={busy || skyline.busy}
                        onClick={() => {
                          void install(project, 'disable');
                        }}
                      >
                        Disable
                      </Button>
                    </>
                  )}
                </div>
                {tab === 'modpack' && (
                  <p className={styles.muted}>
                    Installed in a separate Skyline profile. Components that need native-code
                    permission remain disabled until their SDK build is approved.
                  </p>
                )}
              </article>
            ))}
          </div>
          {rows.length > visible && (
            <Button disabled={busy} onClick={() => setVisible((value) => value + 24)}>
              Load more projects · {visible} of {rows.length}
            </Button>
          )}
          {tab === 'installed' && (
            <details className={styles.intro}>
              <summary>Build exact-SDK native mods</summary>
              <p>
                Portable API 0.2 packages do not need this step. Native-code mods require the
                selected published Rust build’s matching SDK and toolchain.
              </p>
              <label>
                <input
                  type="checkbox"
                  checked={trust}
                  onChange={(e) => {
                    setTrust(e.target.checked);
                  }}
                />{' '}
                I allow the installed native mods to run with my account’s permissions.
              </label>
              <br />
              <label>
                <input
                  type="checkbox"
                  checked={backups}
                  onChange={(e) => {
                    setBackups(e.target.checked);
                  }}
                />{' '}
                Back up worlds if a native mod change affects their saved content.
              </label>
              <div className={styles.actions}>
                <Button
                  disabled={busy || !trust || !skyline.installation}
                  onClick={() => {
                    void buildNative();
                  }}
                >
                  Build native mods
                </Button>
                <Button
                  disabled={busy || !skyline.installation}
                  onClick={() => {
                    void buildNative(true);
                  }}
                >
                  Use base client
                </Button>
              </div>
            </details>
          )}
          {busy && <p role="status">Working with Horizon’s verified content installer…</p>}
          {!busy && rows.length === 0 && error === null && (
            <p>No content found for this category and search.</p>
          )}
        </>
      )}
      {message !== null && <p role="status">{message}</p>}
      {error !== null && <Notice tone="danger">{error}</Notice>}
    </Screen>
  );
}
