import { defaultBuilds, versionLabel } from './versions';
import { useCallback, useEffect, useRef, useState, type ReactNode, type ComponentProps } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { Button } from '../../components/Button';
import { Dialog } from '../../components/Dialog';
import { Icon } from '../../components/Icon';
import { Notice } from '../../components/Notice';
import { Screen } from '../../components/Screen';
import { Logo } from '../../components/Logo';
import { QuitControl } from '../../app/QuitControl';
import shell from '../../app/App.module.css';
import forms from '../../components/forms.module.css';
import bar from '../../app/LaunchBar.module.css';
import styles from './Skyline.module.css';
import { data, type Installation } from './api';
import { InstallationEditor } from './InstallationEditor';
import { InstanceTile } from '../../components/InstanceTile';
import { BarSnow } from '../themes/Snow';
import { pictureKey } from './pictures';
import { Context, useSkyline } from './context';
import { cloudAccountOrigin } from './AccountChallenge';

export interface NativeVersion {
  id: string;
  title: string;
  ready: boolean;
  installed: boolean;
  downloadable: boolean;
  singleplayerOnly: boolean;
  note: string;
}
interface Status {
  username: string | null;
  versions: NativeVersion[];
  selection?: { username: string; version: string } | null;
  linkError?: string | null;
}
type OperationKind = 'download' | 'prepare' | 'launch';
interface OperationProgress {
  message: string;
  bytes: number | null;
  total: number | null;
  seconds: number | null;
  step: number | null;
}

export interface SkylineState extends Status {
  instances: Installation[];
  installation: string | null;
  chooseInstallation: (installation: Installation) => void;
  createInstallation: (name: string, picture: string) => Promise<Installation | null>;
  selected: string;
  select: (version: string) => void;
  setupDone: boolean;
  finishSetup: () => void;
  mode: string;
  setMode: (mode: string) => void;
  busy: boolean;
  restoring: boolean;
  catalogLoading: boolean;
  operation: OperationKind | null;
  progress: OperationProgress | null;
  cancelling: boolean;
  cancel: () => Promise<void>;
  setContentBusy: (busy: boolean) => void;
  error: string | null;
  message: string | null;
  signIn: (username: string, password: string, captchaToken?: string) => Promise<boolean>;
  verifySignUp: (email: string, code: string) => Promise<boolean>;
  clearFeedback: () => void;
  signOut: () => Promise<void>;
  refresh: () => Promise<void>;
  play: (server?: string) => Promise<void>;
  install: () => Promise<void>;
  prepare: (folder: string, serverJar?: string, javaHome?: string) => Promise<void>;
  openPage: (
    page: 'signup' | 'recovery' | 'account' | 'website' | 'terms' | 'privacy',
  ) => Promise<void>;
}
const errorText = (error: unknown) =>
  typeof error === 'string'
    ? error
    : error instanceof Error
      ? error.message
      : 'Skyline could not finish this request.';

export function SkylineProvider({ children }: { children: ReactNode }) {
  const [status, setStatus] = useState<Status>({ username: null, versions: [] });
  const [selected, setSelected] = useState(() => localStorage.getItem('skyline-version') ?? '');
  const selectionRef = useRef(0);
  const sessionRef = useRef(0);
  const catalogRef = useRef(0);
  const [restoring, setRestoring] = useState(true);
  const [catalogLoading, setCatalogLoading] = useState(true);
  const [operation, setOperation] = useState<OperationKind | null>(null);
  const [progress, setProgress] = useState<OperationProgress | null>(null);
  const [cancelling, setCancelling] = useState(false);
  const operationActive = useRef(false);
  const [instances, setInstances] = useState<Installation[]>([]);
  const [installation, setInstallation] = useState<string | null>(null);
  const [setupDone, finishSetup] = useState(false);
  const [mode, setMode] = useState('singleplayer');
  const [busy, setBusy] = useState(false);
  const [contentBusy, setContentBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  useEffect(() => {
    if (selected) localStorage.setItem('skyline-version', selected);
  }, [selected]);

  const applyVersions = useCallback((versions: NativeVersion[], link?: string) => {
    setSelected((current) => {
      if (link) return link;
      if (versions.some((version) => version.id === current &&
          (version.ready || version.installed || version.downloadable))) return current;
      const choices = defaultBuilds(versions);
      return choices.find((v) => v.ready)?.id ??
        choices.find((v) => v.downloadable || v.installed)?.id ?? '';
    });
  }, []);

  const loadCatalog = useCallback(async (local: NativeVersion[]) => {
    const request = ++catalogRef.current;
    setCatalogLoading(true);
    try {
      const published = await invoke<NativeVersion[]>('skyline_catalog');
      if (catalogRef.current !== request) return;
      const merged = new Map(published.map((row) => [row.id, row]));
      for (const row of local) {
        if (row.ready || !merged.has(row.id)) merged.set(row.id, row);
      }
      const versions = [...merged.values()];
      setStatus((current) => ({ ...current, versions }));
      applyVersions(versions);
    } catch {
      // Curated versions are already usable without the upstream archive catalog.
    } finally {
      if (catalogRef.current === request) setCatalogLoading(false);
    }
  }, [applyVersions]);

  const loadLibrary = useCallback(async (session: number) => {
    try {
      const library = await data<{ instances: Installation[] }>('instances.list');
      if (sessionRef.current !== session) return;
      setInstances(library.instances);
      setInstallation((current) => library.instances.some((i) => i.id === current) ? current : null);
    } catch {
      // The default version is available even when the optional cloud library is slow.
    }
  }, []);

  const readLocal = useCallback(async () => {
    const local = await invoke<Status>('skyline_status', { cached: true });
    setStatus((current) => ({ ...current, versions: local.versions }));
    applyVersions(local.versions);
    return local;
  }, [applyVersions]);

  const refresh = useCallback(async () => {
    try {
      const local = await readLocal();
      void loadCatalog(local.versions);
    } catch (error) {
      setError(errorText(error));
      setCatalogLoading(false);
    }
  }, [readLocal, loadCatalog]);

  const restore = useCallback(async () => {
    const session = sessionRef.current;
    const selection = selectionRef.current;
    try {
      const next = await invoke<Status>('skyline_status');
      if (sessionRef.current !== session) return;
      setStatus((current) => ({
        ...current, username: next.username, selection: next.selection ?? null, linkError: next.linkError ?? null,
      }));
      if (next.selection && selectionRef.current === selection) {
        setInstallation(null);
        applyVersions(next.versions, next.selection.version);
      }
      if (next.linkError) setError(next.linkError);
      if (next.username) void loadLibrary(session);
      else {
        setInstances([]);
        setInstallation(null);
      }
    } catch (error) {
      if (sessionRef.current === session) setError(errorText(error));
    } finally {
      if (sessionRef.current === session) setRestoring(false);
    }
  }, [applyVersions, loadLibrary]);
  useEffect(() => {
    const timer = setTimeout(() => {
      const session = sessionRef.current;
      void readLocal().then((local) => {
        if (sessionRef.current === session && local.username) {
          setStatus((current) => ({ ...current, username: local.username }));
        }
        void loadCatalog(local.versions);
      }).catch(() => setCatalogLoading(false)).finally(() => {
        void restore();
      });
    }, 0);
    return () => clearTimeout(timer);
  }, [readLocal, loadCatalog, restore]);

  useEffect(() => {
    const stop = listen('skyline-link-received', () => {
      void restore();
    });
    return () => {
      void stop.then((unlisten) => {
        unlisten();
      });
    };
  }, [restore]);
  useEffect(() => {
    const stop = listen<string>('skyline-launch-progress', (event) => {
      setMessage(event.payload);
    });
    return () => {
      void stop.then((unlisten) => {
        unlisten();
      });
    };
  }, []);
  useEffect(() => {
    const stop = listen<OperationProgress>('skyline-operation-progress', ({ payload }) => {
      if (operationActive.current) setProgress(payload);
    });
    return () => { void stop.then((unlisten) => unlisten()); };
  }, []);

  const acceptSession = (username: string) => {
    const session = ++sessionRef.current;
    setRestoring(false);
    setStatus((current) => ({ ...current, username, selection: null }));
    setInstances([]);
    setInstallation(null);
    void loadLibrary(session);
  };
  const signIn = async (username: string, password: string, captchaToken?: string) => {
    if (busy || restoring) return false;
    setBusy(true);
    setError(null);
    setMessage(null);
    try {
      const verified = await invoke<string>('skyline_sign_in', {
        username: username.trim(),
        password,
        captchaToken,
      });
      acceptSession(verified);
      return true;
    } catch (error) {
      setError(errorText(error));
      return false;
    } finally {
      setBusy(false);
    }
  };
  const verifySignUp = async (email: string, code: string) => {
    if (busy || restoring) return false;
    setBusy(true);
    setError(null);
    setMessage(null);
    try {
      const username = await invoke<string>('skyline_signup_verify', { email, code });
      acceptSession(username);
      return true;
    } catch (error) {
      setError(errorText(error));
      return false;
    } finally {
      setBusy(false);
    }
  };
  const signOut = async () => {
    if (busy) return;
    setBusy(true);
    try {
      const warning = await invoke<string | null>('skyline_sign_out');
      ++sessionRef.current;
      setRestoring(false);
      setStatus((current) => ({ ...current, username: null }));
      setInstances([]);
      setInstallation(null);
      finishSetup(false);
      setError(warning ?? null);
    } catch (error) {
      setError(errorText(error));
    } finally {
      setBusy(false);
    }
  };
  const runOperation = async (
    kind: OperationKind, message: string, command: string, args: Record<string, unknown>,
  ) => {
    if (busy || contentBusy || operationActive.current) return;
    operationActive.current = true;
    setBusy(true);
    setOperation(kind);
    setProgress({ message, bytes: null, total: null, seconds: null, step: null });
    setError(null);
    setMessage(null);
    try {
      setMessage(await invoke<string>(command, args));
    } catch (error) {
      if (errorText(error) === 'Operation cancelled.') setMessage('Cancelled. You can try again.');
      else setError(errorText(error));
    } finally {
      operationActive.current = false;
      setOperation(null);
      setProgress(null);
      setCancelling(false);
      setBusy(false);
      // Local state reflects a finished install even if the remote catalog is unreachable.
      void refresh();
    }
  };
  const cancel = async () => {
    if (!operationActive.current || cancelling) return;
    setCancelling(true);
    try {
      await invoke('skyline_cancel');
    } catch (error) {
      setCancelling(false);
      setError(errorText(error));
    }
  };
  const play = (server?: string) => runOperation(
    'launch', 'Getting the game ready…', 'skyline_play',
    { version: selected, installation, server },
  );
  const openPage: SkylineState['openPage'] = async (page) => {
    try {
      await invoke('skyline_open_page', { page });
    } catch (error) {
      setError(errorText(error));
    }
  };
  const chooseInstallation = (instance: Installation) => {
    ++selectionRef.current;
    setInstallation(instance.id);
    setSelected(instance.version);
    setMode('singleplayer');
  };
  const createInstallation = async (name: string, picture: string) => {
    if (busy) return null;
    setBusy(true);
    setError(null);
    try {
      const saved = await data<Installation>('instances.save', {
        name,
        picture,
        version: selected,
      });
      setInstances((current) => [saved, ...current]);
      chooseInstallation(saved);
      setMessage('Installation created. Its worlds and settings use their own folder.');
      return saved;
    } catch (error) {
      setError(errorText(error));
      return null;
    } finally {
      setBusy(false);
    }
  };
  const install = () => runOperation(
    'download', 'Connecting to the download server…', 'skyline_install', { version: selected },
  );
  const prepare = (folder: string, serverJar?: string, javaHome?: string) => runOperation(
    'prepare', 'Checking your matching Minecraft files…', 'skyline_prepare',
    { version: selected, minecraft: folder, serverJar: serverJar?.trim() || null,
      javaHome: javaHome?.trim() || null },
  );
  return (
    <Context.Provider
      value={{
        ...status,
        instances,
        installation,
        chooseInstallation,
        createInstallation,
        selected,
        select: (version) => {
          ++selectionRef.current;
          setInstallation(null);
          setSelected(version);
          setMode('singleplayer');
        },
        setupDone,
        finishSetup: () => {
          finishSetup(true);
        },
        mode,
        setMode,
        busy: busy || contentBusy,
        restoring,
        catalogLoading,
        operation,
        progress,
        cancelling,
        cancel,
        setContentBusy,
        error,
        message,
        signIn,
        verifySignUp,
        clearFeedback: () => {
          setError(null);
          setMessage(null);
        },
        signOut,
        refresh,
        play,
        openPage,
        install,
        prepare,
      }}
    >
      {children}
    </Context.Provider>
  );
}

export function SkylineProgress() {
  const { progress, operation, cancel, cancelling } = useSkyline();
  const [elapsed, setElapsed] = useState(0);
  useEffect(() => {
    if (operation !== 'launch') return;
    const started = performance.now();
    const timer = setInterval(() => setElapsed(Math.floor((performance.now() - started) / 1000)), 1000);
    return () => clearInterval(timer);
  }, [operation]);
  if (!progress) return null;
  const { bytes, total, seconds, step } = progress;
  const percent = bytes !== null && total ? Math.floor((100 * bytes) / total) : null;
  const mib = (value: number) => (value / 1048576).toFixed(1);
  const remaining = seconds === null ? '' : seconds < 60
    ? ' · About ' + Math.max(1, Math.ceil(seconds)) + ' sec left'
    : ' · About ' + Math.ceil(seconds / 60) + ' min left';
  return (
    <section className={styles.operation}>
      <div>
        <span role="status">{cancelling ? 'Cancelling…' : progress.message}</span>
        <progress max={step === null ? 100 : 5} value={percent ?? step ?? undefined}
          aria-label={step === null ? 'Download or preparation progress' : 'Game startup stages'} />
        {bytes !== null && total !== null && (
          <small>{percent}% · {mib(bytes)} of {mib(total)} MiB{remaining}</small>
        )}
        {step !== null && <small>Startup step {step} of 5 · {elapsed} sec elapsed</small>}
      </div>
      <Button onClick={() => void cancel()} disabled={cancelling}>Cancel</Button>
    </section>
  );
}

export function NativeVersions() {
  const skyline = useSkyline();
  const [query, setQuery] = useState('');
  const [advanced, setAdvanced] = useState(false);
  const [folder, setFolder] = useState('');
  const [serverJar, setServerJar] = useState('');
  const [javaHome, setJavaHome] = useState('');
  const chosen = skyline.versions.find((v) => v.id === skyline.selected);
  return (
    <div>
      <label className={styles.pick}>
        Find a Rust version
        <input
          className={forms.input}
          type="search"
          placeholder="Minecraft version or Horizon build"
          value={query}
          onChange={(e) => {
            setQuery(e.target.value);
          }}
        />
      </label>
      <label className={styles.pick}>
        <span>
          <input
            type="checkbox"
            checked={advanced}
            onChange={(event) => setAdvanced(event.target.checked)}
          />{' '}
          Show nightly builds and archives
        </span>
      </label>
      <div className={styles.versions} role="radiogroup" aria-label="Native Rust versions">
        {(advanced ? skyline.versions : defaultBuilds(skyline.versions, skyline.selected))
          .filter((v) => `${v.title} ${v.id}`.toLowerCase().includes(query.toLowerCase()))
          .map((version) => (
            <label
              key={version.id}
              className={[styles.version, version.id === skyline.selected && styles.selected]
                .filter(Boolean)
                .join(' ')}
            >
              <input
                type="radio"
                name="skyline-native-version"
                checked={version.id === skyline.selected}
                disabled={skyline.busy}
                onChange={() => {
                  skyline.select(version.id);
                }}
              />
              <span className={styles.versionHead}>
                <strong>{advanced ? version.title : versionLabel(version)}</strong>
                <span className={styles.chip}>Native Rust</span>
              </span>
              <p>{version.note}</p>
              <span className={styles.ready}>
                {version.ready
                  ? 'Ready to play'
                  : version.installed
                    ? 'Client installed · game files needed'
                    : version.downloadable
                      ? 'Available to download'
                      : 'Unavailable archive'}
              </span>
            </label>
          ))}
        {skyline.versions.length === 0 && (
          <p role="status">{skyline.catalogLoading ? 'Loading versions…' : 'No versions available. Refresh to check again.'}</p>
        )}
      </div>
      <div className={styles.actions}>
        {chosen && !chosen.ready && !chosen.installed && (
          <Button
            variant="primary"
            disabled={!chosen.downloadable || skyline.busy}
            onClick={() => {
              void skyline.install();
            }}
          >
            Download client
          </Button>
        )}
        {chosen?.installed && !chosen.ready && (
          <>
            <label className={styles.pick}>
              Minecraft folder (blank uses the default)
              <input
                className={forms.input}
                value={folder}
                onChange={(e) => {
                  setFolder(e.target.value);
                }}
                placeholder="Your existing Minecraft installation"
              />
            </label>
            {chosen && ['26.3', '26.4'].includes(chosen.id) && (
              <details className={styles.pick}>
                <summary>Optional preparation files</summary>
                <p className={styles.muted}>
                  Preparation uses your local Minecraft assets and sounds. If needed, Skyline
                  downloads the matching official server file from Mojang as data for preparation.
                </p>
                <label>
                  Existing matching server JAR (optional)
                  <input
                    className={forms.input}
                    value={serverJar}
                    onChange={(event) => setServerJar(event.target.value)}
                    placeholder="Leave blank to obtain the matching file"
                  />
                </label>
                <label>
                  Java 25 runtime folder (optional)
                  <input
                    className={forms.input}
                    value={javaHome}
                    onChange={(event) => setJavaHome(event.target.value)}
                    placeholder="Auto-detect the installed runtime"
                  />
                </label>
              </details>
            )}
            <Button
              disabled={skyline.busy}
              onClick={() => {
                void skyline.prepare(folder, serverJar, javaHome);
              }}
            >
              Prepare game files
            </Button>
          </>
        )}
      </div>

    </div>
  );
}
export const SkylineInstallations: (
  props: ComponentProps<typeof import('../instances/InstancesView').InstancesView>,
) => ReactNode = () => {
  const skyline = useSkyline();
  const [manage, setManage] = useState(false);
  return (
    <Screen
      title="What do you want to play?"
      actions={
        <Button
          onClick={() => {
            void skyline.refresh();
          }}
        >
          Refresh Rust versions
        </Button>
      }
    >
      <InstallationEditor
        onManage={() => {
          setManage(true);
        }}
      />
      {manage && (
        <Dialog
          title="Rust versions"
          onClose={() => {
            setManage(false);
          }}
          wide
        >
          <NativeVersions />
          <SkylineProgress />
        </Dialog>
      )}
      {skyline.error !== null && <Notice tone="danger">{skyline.error}</Notice>}
      {skyline.message !== null && <p role="status">{skyline.message}</p>}
    </Screen>
  );
};
export const SkylineAccount: (
  props: ComponentProps<typeof import('../accounts/AccountView').AccountView>,
) => ReactNode = () => {
  const skyline = useSkyline();
  return (
    <Screen title="Skyline account">
      <div className={styles.intro}>
        <span className={styles.chip}>Verified Skyline identity</span>
        <h3>{skyline.username}</h3>
        <p>Your Skyline profile, appearance and friends, together in one place.</p>
        <div className={styles.actions}>
          <Button
            onClick={() => {
              void skyline.openPage('account');
            }}
          >
            Manage account on website
          </Button>
          <Button
            onClick={() => {
              void skyline.signOut();
            }}
            disabled={skyline.busy}
          >
            Sign out
          </Button>
        </div>
        {!cloudAccountOrigin && (
          <p className={styles.muted}>Local preview · email verification uses local test codes.</p>
        )}
      </div>
      {skyline.error !== null && <Notice tone="danger">{skyline.error}</Notice>}
    </Screen>
  );
};
export const SkylineLaunchBar: (
  props: ComponentProps<typeof import('../../app/LaunchBar').LaunchBar>,
) => ReactNode = () => {
  const skyline = useSkyline();
  const chosen = skyline.versions.find((v) => v.id === skyline.selected);
  const installation = skyline.instances.find((i) => i.id === skyline.installation);
  return (
    <footer className={bar.bar} aria-label="Skyline native Rust launch controls">
      <BarSnow />
      <div className={bar.chosen}>
        <InstanceTile
          id={installation?.id ?? 'skyline-current'}
          size={40}
          look={{ kind: 'art', key: pictureKey(installation?.picture), ground: null }}
        />
        <div className={bar.what}>
          <strong className={bar.name}>
            {installation?.name ?? chosen?.title ?? 'Choose a version'}
          </strong>
          <span className={bar.note} title={skyline.message ?? undefined}>
            {skyline.progress
              ? skyline.progress.message
              : `${chosen?.singleplayerOnly ? 'Singleplayer' : 'Singleplayer and multiplayer'} · Native Rust`}
          </span>
        </div>
      </div>
      <div className={bar.end}>
        {skyline.operation ? (
          <SkylineProgress />
        ) : (
          <Button
            className={[bar.launch, styles.playButton].join(' ')}
            variant="primary"
            size="large"
            disabled={!skyline.username || !chosen || !(chosen.ready || chosen.installed || chosen.downloadable) || skyline.busy}
            onClick={() => {
              if (chosen?.ready || chosen?.installed) void skyline.play();
              else void skyline.install();
            }}
          >
            <Icon name={chosen?.ready || chosen?.installed ? 'play' : 'downloads'} size={22} className={bar.playIcon} />
            {chosen?.ready || chosen?.installed ? 'Play' : 'Download'}
          </Button>
        )}
      </div>
    </footer>
  );
};
export function SkylineRailUser({
  onOpen,
  activeKind,
}: ComponentProps<typeof import('../../app/RailUser').RailUser>) {
  const skyline = useSkyline();
  return (
    <div className={shell.user}>
      <button type="button" className={shell.userButton} onClick={onOpen} title="Skyline account">
        <Logo />
        <span className={shell.userText}>
          <span className={shell.userName}>{skyline.username ?? 'Sign in'}</span>
          <span className={shell.userNote}>Skyline account</span>
        </span>
      </button>
      <QuitControl activeKind={activeKind} noButton />
    </div>
  );
}

export function SkylineDownloads({
  onSheet,
}: ComponentProps<typeof import('../downloads/DownloadManager').DownloadManager>) {
  const skyline = useSkyline();
  const [open, setOpen] = useState(false);
  return (
    <>
      <button
        type="button"
        className={shell.navItem}
        onClick={() => {
          onSheet?.();
          setOpen(true);
        }}
      >
        <Icon name="downloads" size={20} />
        <span className={shell.navLabel}>Downloads</span>
      </button>
      {open && (
        <Dialog
          title="Rust client downloads"
          onClose={() => {
            setOpen(false);
          }}
          wide
        >
          <SkylineProgress />
          <h3>Installed native clients</h3>
          {skyline.versions
            .filter((version) => version.installed)
            .map((version) => (
              <div key={version.id} className={styles.intro}>
                <strong>{version.title}</strong>
                <p>{version.note}</p>
              </div>
            ))}
          {skyline.error !== null && <Notice tone="danger">{skyline.error}</Notice>}
          <p className={styles.muted}>
            Downloads are checked by Horizon’s signed release installer. Matching Minecraft game
            files are prepared separately from your local installation.
          </p>
        </Dialog>
      )}
    </>
  );
}
