import { SkylineVersionPicker } from './InstallationEditor';
import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type ComponentProps,
  type ReactNode,
} from 'react';
import { SkinViewer } from 'skinview3d';
import { Icon } from '../../components/Icon';
import { Button } from '../../components/Button';
import { Dialog } from '../../components/Dialog';
import { Logo } from '../../components/Logo';
import { Notice } from '../../components/Notice';
import { Screen } from '../../components/Screen';
import { MonitorView } from '../servers/monitor/MonitorView';
import { useSkyline } from './context';
import {
  data,
  problem,
  type Friend,
  type Group,
  type Message,
  type Server,
  type World,
} from './api';
import forms from '../../components/forms.module.css';
import shell from '../../app/App.module.css';
import styles from './Skyline.module.css';
import gameplay from '../../assets/skyline-gameplay.png';
import { onShowFriends, onHideFriends } from '../friends/showChat';
import { normalizeSkinPng } from './skinPng';
import { cloudAccountOrigin } from './AccountChallenge';

function useRemote<T>(action: string, initial: T, interval = 0) {
  const skyline = useSkyline();
  const initialValue = useRef(initial);
  const owner = skyline.username;
  const latestOwner = useRef(owner);
  latestOwner.current = owner;
  const [record, setRecord] = useState<{ owner: string | null; value: T }>({
      owner,
      value: initial,
    }),
    [error, setError] = useState<string | null>(null);
  const [loadingOwner, setLoadingOwner] = useState<string | null>(null);
  const reload = useCallback(async () => {
    if (!owner) return;
    setLoadingOwner(owner);
    try {
      const value = await data<T>(action);
      if (latestOwner.current !== owner) return;
      setRecord({ owner, value });
      setError(null);
    } catch (error) {
      if (latestOwner.current === owner) setError(problem(error));
    } finally {
      if (latestOwner.current === owner) setLoadingOwner(null);
    }
  }, [action, owner]);
  useEffect(() => {
    const initial = setTimeout(() => {
      void reload();
    }, 0);
    if (interval) {
      const timer = setInterval(() => {
        if (!document.hidden) void reload();
      }, interval);
      return () => {
        clearTimeout(initial);
        clearInterval(timer);
      };
    }
    return () => {
      clearTimeout(initial);
    };
  }, [reload, interval]);
  return {
    value: record.owner === owner ? record.value : initialValue.current,
    reload,
    loading: owner !== null && (record.owner !== owner ? error === null : loadingOwner === owner),
    error: record.owner === owner ? error : null,
    setError,
  };
}
function Issue({ text }: { text: string | null }) {
  return text === null ? null : <Notice tone="danger">{text}</Notice>;
}

export function SkylineAddServer({
  onBack,
  initialAddress = '',
}: ComponentProps<typeof import('../servers/monitor/AddServer').AddServer>) {
  const skyline = useSkyline();
  const [name, setName] = useState(''),
    [address, setAddress] = useState(initialAddress),
    [description, setDescription] = useState(''),
    [nickname, setNickname] = useState(''),
    [error, setError] = useState<string | null>(null),
    [saved, setSaved] = useState<string | null>(null),
    [busy, setBusy] = useState(false);
  const version = skyline.versions.find((item) => item.id === skyline.selected);
  const canJoin = version && !version.singleplayerOnly &&
    (version.ready || version.installed || version.downloadable);
  const save = async () => {
    setError(null);
    setBusy(true);
    try {
      const { id } = await data<{ id: string }>('servers.add', {
        name,
        address,
        description,
        nickname: nickname.trim() || undefined,
      });
      setSaved(id);
    } catch (error) {
      setError(problem(error));
    } finally {
      setBusy(false);
    }
  };
  return (
    <Screen title="Add a server" back={<Button onClick={onBack}>Back to servers</Button>}>
      {!skyline.username ? (
        <>
          <Notice tone="info">Sign in with your Skyline account to add a server.</Notice>
          <Button
            onClick={() => {
              void skyline.signOut();
            }}
          >
            Sign in to Skyline
          </Button>
        </>
      ) : saved ? (
        <div className={styles.intro}>
          <h3>{name.trim()}</h3>
          <p>Joining as <strong>{nickname.trim() || skyline.username?.toLowerCase()}</strong>.</p>
          <div className={styles.actions}>
            <Button variant="primary" disabled={!canJoin || skyline.busy} onClick={() => void skyline.play(saved)}>
              {version?.ready || version?.installed ? 'Join server' : 'Prepare and join'}
            </Button>
            <Button onClick={onBack}>Back to servers</Button>
          </div>
          {!canJoin && <p className={styles.muted}>Choose a multiplayer version to join.</p>}
        </div>
      ) : (
        <form
          className={styles.editorForm}
          onSubmit={(e) => {
            e.preventDefault();
            void save();
          }}
        >
          <label>
            Server name
            <input
              className={forms.input}
              required
              maxLength={64}
              value={name}
              onChange={(e) => {
                setName(e.target.value);
              }}
            />
          </label>
          <label>
            Server address
            <input
              className={forms.input}
              required
              maxLength={255}
              placeholder="play.example.com:25565"
              value={address}
              onChange={(e) => {
                setAddress(e.target.value);
              }}
            />
          </label>
          <label>
            Name on this server
            <input
              className={forms.input}
              value={nickname}
              maxLength={16}
              minLength={3}
              pattern="[A-Za-z0-9_]+"
              placeholder={skyline.username?.toLowerCase() ?? 'Your Skyline name'}
              autoCapitalize="none"
              spellCheck={false}
              onChange={(event) => setNickname(event.target.value)}
            />
          </label>
          <p className={styles.muted}>
            Optional. If you already have an account on this server, enter its exact spelling,
            including capital letters.
          </p>
          <label>
            Description
            <textarea
              className={forms.input}
              maxLength={1000}
              value={description}
              onChange={(e) => {
                setDescription(e.target.value);
              }}
            />
          </label>
          <Button type="submit" variant="primary" disabled={busy}>
            {busy ? 'Saving…' : 'Add server'}
          </Button>
        </form>
      )}
      <Issue text={error} />
    </Screen>
  );
}
function ServerProfile({
  server,
  reload,
  fail,
}: {
  server: Server;
  reload: () => Promise<void>;
  fail: (text: string) => void;
}) {
  const skyline = useSkyline();
  const [nickname, setNickname] = useState(server.nickname ?? '');
  const [busy, setBusy] = useState(false);
  const chosenNickname = nickname.trim();
  const changed = chosenNickname !== (server.nickname ?? '');
  const validNickname = !chosenNickname || /^[A-Za-z0-9_]{3,16}$/.test(chosenNickname);
  const save = async () => {
    setBusy(true);
    try {
      await data('servers.profile', { id: server.id, nickname: nickname.trim() || null });
      await reload();
    } catch (error) {
      fail(problem(error));
    } finally {
      setBusy(false);
    }
  };
  const version = skyline.versions.find((item) => item.id === skyline.selected);
  const ready = version?.ready || version?.installed;
  const canJoin = version && !version.singleplayerOnly && (ready || version.downloadable);
  const join = async () => {
    if (!validNickname) return;
    setBusy(true);
    try {
      if (changed) {
        await data('servers.profile', { id: server.id, nickname: chosenNickname || null });
        void reload();
      }
      await skyline.play(server.id);
    } catch (error) {
      fail(problem(error));
    } finally {
      setBusy(false);
    }
  };
  return (
    <article className={styles.intro}>
      <h3>{server.name}</h3>
      <p>{server.description}</p>
      <code>{server.address}</code>
      <label className={styles.pick}>
        Name on this server
        <input
          className={forms.input}
          value={nickname}
          maxLength={16}
          pattern="[A-Za-z0-9_]{3,16}"
          placeholder={skyline.username?.toLowerCase() ?? 'Skyline name'}
          autoCapitalize="none"
          spellCheck={false}
          onChange={(event) => setNickname(event.target.value)}
        />
      </label>
      <p className={styles.muted}>
        Joining as <strong>{chosenNickname || skyline.username?.toLowerCase()}</strong>.
        If you already have an account on this server, match its spelling and capital letters.
      </p>
      <div className={styles.actions}>
        <Button
          disabled={busy || !changed || !validNickname}
          onClick={() => {
            void save();
          }}
        >
          {busy ? 'Saving…' : 'Save server profile'}
        </Button>
        <Button
          variant="primary"
          disabled={!canJoin || skyline.busy || busy || !validNickname}
          onClick={() => {
            void join();
          }}
        >
          {changed ? 'Save and join' : ready ? 'Join server' : 'Prepare and join'}
        </Button>
        <Button
          onClick={() => {
            void navigator.clipboard
              .writeText(server.address)
              .catch((error) => fail(problem(error)));
          }}
        >
          Copy address
        </Button>
      </div>
      {!canJoin && (
        <p className={styles.muted}>Choose a multiplayer version to join.</p>
      )}
    </article>
  );
}
export function SkylineServers(
  props: ComponentProps<typeof import('../servers/ServersView').ServersView>,
) {
  const skyline = useSkyline();
  const remote = useRemote<{ servers: Server[] }>('servers.list', { servers: [] });
  const [page, setPage] = useState<'home' | 'catalog' | 'add'>('home');
  const [query, setQuery] = useState('');
  const saved = Array.isArray(remote.value.servers) ? remote.value.servers : [];
  const visible = saved.filter((server) =>
    server?.id && [server.name, server.address].join(' ').toLowerCase().includes(query.trim().toLowerCase()),
  );
  if (page === 'catalog')
    return (
      <MonitorView
        snapshot={props.snapshot}
        start="catalog"
        onBack={() => {
          setPage('home');
        }}
      />
    );
  if (page === 'add')
    return (
      <SkylineAddServer
        snapshot={props.snapshot}
        onBack={() => {
          setPage('home');
          void remote.reload();
        }}
        onMine={() => {
          setPage('home');
          void remote.reload();
        }}
      />
    );
  return (
    <Screen
      title="Servers"
      actions={
        <input
          className={forms.input}
          type="search"
          aria-label="Find a server"
          placeholder="Server name or address"
          value={query}
          onChange={(e) => {
            setQuery(e.target.value);
          }}
        />
      }
    >
      <div className={styles.serverHero}>
        <img src={gameplay} alt="A world rendered by the Skyline native Rust client" />
        <div>
          <span className={styles.chip}>Skyline communities</span>
          <h3>Find your next adventure.</h3>
          <p>Add or select a saved server to choose the exact name you join with.</p>
          <div className={styles.actions}>
            <Button
              variant="primary"
              onClick={() => {
                setPage('catalog');
              }}
            >
              Open the catalog
            </Button>
            <Button
              onClick={() => {
                setPage('add');
              }}
            >
              Add a server
            </Button>
          </div>
        </div>
      </div>
      <div className={styles.actions}>
        <SkylineVersionPicker multiplayer />
        <Button onClick={() => void remote.reload()} disabled={remote.loading}>Refresh saved servers</Button>
      </div>
      {remote.loading && saved.length === 0 && <p role="status">Loading saved servers…</p>}
      {!remote.loading && remote.error === null && visible.length === 0 && (
        <p>{query.trim() ? 'No saved servers match your search.' : 'Add a server to save it here.'}</p>
      )}
      <div className={styles.library}>
        {visible.map((server) => (
          <ServerProfile key={server.id} server={server} reload={remote.reload} fail={remote.setError} />
        ))}
      </div>
      <Issue text={remote.error} />
      <Issue text={skyline.error} />
    </Screen>
  );
}

export const SkylineWorlds: (
  props: Partial<ComponentProps<typeof import('../worlds/WorldsView').WorldsView>>,
) => ReactNode = () => {
  const skyline = useSkyline(),
    remote = useRemote<{ worlds: World[] }>('worlds.list', { worlds: [] });
  const [acknowledge, setAcknowledge] = useState(false),
    [message, setMessage] = useState<string | null>(null),
    [busy, setBusy] = useState(false);
  const copy = async (id: string) => {
    setBusy(true);
    try {
      const result = await data<{ name: string }>('worlds.import', {
        id,
        version: skyline.selected,
        installation: skyline.installation,
        acknowledge,
      });
      setMessage(`Imported a separate copy: ${result.name}`);
      await remote.reload();
    } catch (error) {
      remote.setError(problem(error));
    } finally {
      setBusy(false);
    }
  };
  return (
    <Screen
      title="Worlds"
      actions={
        <Button
          onClick={() => {
            void remote.reload();
          }}
        >
          Find existing worlds
        </Button>
      }
    >
      <div className={styles.worldHero}>
        <section className={styles.worldScene}>
          <img src={gameplay} alt="A world running in Skyline’s Rust client" />
          <div>
            <h3>Your own worlds</h3>
            <p>Continue exploring or bring a world from your existing Minecraft installation.</p>
          </div>
        </section>
        <div className={styles.intro}>
          <h3>Local worlds</h3>
          <p>
            Detected Minecraft and Skyline saves appear here. Imports create a separate copy for the
            chosen Rust version.
          </p>
          <label>
            <input
              type="checkbox"
              checked={acknowledge}
              onChange={(e) => {
                setAcknowledge(e.target.checked);
              }}
            />{' '}
            I checked version compatibility and want to import a copy.
          </label>
        </div>
      </div>
      <div className={styles.library}>
        {remote.value.worlds.map((world) => (
          <article className={styles.intro} key={world.id}>
            <h3>{world.name}</h3>
            <p>{world.source}</p>
            <Button
              disabled={!acknowledge || busy || !skyline.selected}
              onClick={() => {
                void copy(world.id);
              }}
            >
              Import a copy into {skyline.selected}
            </Button>
          </article>
        ))}
      </div>
      {remote.value.worlds.length === 0 && (
        <p>
          No existing worlds found in the detected folders. A world you create in the Rust client
          will appear after refreshing.
        </p>
      )}
      {message !== null && <p role="status">{message}</p>}
      <Issue text={remote.error} />
    </Screen>
  );
};

function SkinModel({ png, model }: { png: string; model: string }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    if (!canvas.current) return;
    const viewer = new SkinViewer({
      canvas: canvas.current,
      width: 300,
      height: 380,
      renderPaused: true,
      pixelRatio: Math.min(devicePixelRatio || 1, 1.5),
    });
    viewer.controls.enableDamping = false;
    viewer.controls.addEventListener('change', () => viewer.render());
    void viewer
      .loadSkin(`data:image/png;base64,${png}`, {
        model: model === 'slim' ? 'slim' : 'default',
      })
      .then(() => viewer.render())
      .catch(() => undefined);
    return () => {
      viewer.dispose();
    };
  }, [png, model]);
  return <canvas ref={canvas} aria-label="Selected skin preview" />;
}
export const SkylineSkinManager: (
  props: ComponentProps<typeof import('../skins/SkinsView').SkinsView>,
) => ReactNode = () => {
  const skyline = useSkyline(),
    remote = useRemote<{ png: string | null; model: string; preview?: string | null }>('skin.get', {
      png: null,
      model: 'classic',
    });
  const [png, setPng] = useState<string | null>(null),
    [chosenModel, setModel] = useState<string | null>(null),
    [busy, setBusy] = useState(false),
    [message, setMessage] = useState<string | null>(null);
  const shown = png ?? remote.value.png;
  const model = chosenModel ?? remote.value.model;
  const upload = async (file: File | undefined) => {
    if (!file) return;
    if (file.size > 65536) {
      remote.setError('Choose a PNG skin under 64 KB.');
      return;
    }
    try {
      const value = await normalizeSkinPng(file);
      setPng(value);
      setMessage('PNG selected. Apply it to save this skin to your Skyline account.');
    } catch (error) {
      remote.setError(problem(error));
    }
  };
  const save = async (remove = false) => {
    setBusy(true);
    try {
      await data('skin.set', remove ? { remove: true } : { png: shown, model });
      if (remove) setPng(null);
      await remote.reload();
      setMessage(
        remove
          ? 'Skin removed.'
          : 'Skin saved. It is applied on the next launch of a supported Rust client.',
      );
    } catch (error) {
      remote.setError(problem(error));
    } finally {
      setBusy(false);
    }
  };
  return (
    <Screen title="Skin Manager">
      <div className={styles.skinLayout}>
        <section className={styles.skinPreview}>
          {(shown ?? remote.value.preview) ? (
            <SkinModel png={shown ?? remote.value.preview ?? ''} model={model} />
          ) : (
            <>
              <Logo />
              <p>Choose a skin PNG to preview it.</p>
            </>
          )}
        </section>
        <section className={styles.intro}>
          <h3>Your in-game appearance</h3>
          <p>Upload a standard 64×64 or legacy 64×32 Minecraft skin.</p>
          <label className={styles.filePick}>
            Upload a skin
            <input
              type="file"
              accept="image/png,.png"
              onChange={(e) => {
                void upload(e.target.files?.[0]);
              }}
            />
          </label>
          <label className={styles.pick}>
            Body model
            <select
              className={forms.select}
              value={model}
              onChange={(e) => {
                setModel(e.target.value);
              }}
            >
              <option value="classic">Classic</option>
              <option value="slim">Slim</option>
            </select>
          </label>
          <div className={styles.actions}>
            <Button
              variant="primary"
              disabled={!shown || busy}
              onClick={() => {
                void save();
              }}
            >
              {busy ? 'Saving…' : 'Apply skin'}
            </Button>
            <Button
              disabled={!remote.value.png || busy}
              onClick={() => {
                void save(true);
              }}
            >
              Remove skin
            </Button>
          </div>
          <p className={styles.muted}>
            Custom skins currently work with the 26.4 pilot. Apply your skin and restart the game.
            Visibility to other players depends on the server.
          </p>
          {skyline.selected === '26.3' && (
            <Notice tone="warning">
              Your selected 26.3 client does not support this skin hook yet.
            </Notice>
          )}
          {message !== null && <p role="status">{message}</p>}
          <Issue text={remote.error} />
        </section>
      </div>
    </Screen>
  );
};

export function SkylineFriends({
  onOpenAccounts,
}: ComponentProps<typeof import('../friends/FriendsCorner').FriendsCorner>) {
  const skyline = useSkyline(),
    remote = useRemote<{ friends: Friend[]; groups: Group[] }>(
      'friends.list',
      { friends: [], groups: [] },
      10000,
    );
  const [open, setOpen] = useState(false),
    [username, setUsername] = useState(''),
    [peer, setPeer] = useState<string | null>(null),
    [group, setGroup] = useState<string | null>(null),
    [draft, setDraft] = useState(''),
    [messages, setMessages] = useState<Message[]>([]),
    [busy, setBusy] = useState(false),
    [grouping, setGrouping] = useState(false),
    [groupName, setGroupName] = useState(''),
    [members, setMembers] = useState<string[]>([]),
    [memberToAdd, setMemberToAdd] = useState(''),
    [friendError, setFriendError] = useState<string | null>(null),
    [chatError, setChatError] = useState<string | null>(null);
  const acceptedFriends = remote.value.friends.filter((friend) => friend.accepted);
  const selectedGroup = remote.value.groups.find((item) => item.id === group);
  useEffect(
    () =>
      onShowFriends(() => {
        setOpen(true);
      }),
    [],
  );
  useEffect(
    () =>
      onHideFriends(() => {
        setOpen(false);
      }),
    [],
  );
  const reportError = remote.setError;
  const chatRequest = useRef(0);
  const cancelRead = useCallback(() => {
    chatRequest.current += 1;
  }, []);
  const read = useCallback(async () => {
    if (!open || (!peer && !group)) return;
    const current = ++chatRequest.current;
    try {
      const result = await data<{ messages: Message[] }>(
        group ? 'groups.messages' : 'friends.messages',
        group ? { id: group } : { username: peer },
      );
      if (current === chatRequest.current) setMessages(result.messages);
    } catch (error) {
      if (current === chatRequest.current) reportError(problem(error));
    }
  }, [open, peer, group, reportError]);
  useEffect(() => {
    const initial = setTimeout(() => {
      setMessages([]);
      void read();
    }, 0);
    const timer = setInterval(() => {
      void read();
    }, 8000);
    return () => {
      cancelRead();
      clearTimeout(initial);
      clearInterval(timer);
    };
  }, [read, cancelRead]);
  const act = async <T,>(action: string, payload: Record<string, unknown>) => {
    const setError =
      action.startsWith('groups.') || action === 'friends.send' ? setChatError : setFriendError;
    setError(null);
    setBusy(true);
    try {
      const result = await data<T>(action, payload);
      await remote.reload();
      await read();
      return result;
    } catch (error) {
      setError(problem(error));
      return null;
    } finally {
      setBusy(false);
    }
  };
  const send = async () => {
    if (!draft.trim()) return;
    const value = draft;
    const sent = await act(
      group ? 'groups.send' : 'friends.send',
      group ? { id: group, message: value } : { username: peer, message: value },
    );
    if (sent) setDraft('');
  };
  return (
    <>
      <button
        type="button"
        className={shell.navItem}
        onClick={() => {
          setOpen(true);
        }}
      >
        <Icon name="friends" size={20} />
        <span className={shell.navLabel}>Friends</span>
      </button>
      {open && (
        <Dialog
          title="Skyline friends and chats"
          onClose={() => {
            setOpen(false);
          }}
          wide
        >
          {!skyline.username ? (
            <Button
              onClick={() => {
                setOpen(false);
                onOpenAccounts();
              }}
            >
              Sign in to Skyline
            </Button>
          ) : (
            <div className={styles.friendsLayout}>
              <aside>
                <form
                  className={styles.actions}
                  onSubmit={(e) => {
                    e.preventDefault();
                    void act('friends.request', { username });
                  }}
                >
                  <input
                    className={forms.input}
                    required
                    maxLength={16}
                    placeholder="Friend’s Skyline username"
                    aria-label="Friend username"
                    value={username}
                    onChange={(e) => {
                      setUsername(e.target.value);
                    }}
                  />
                  <Button type="submit" disabled={busy}>
                    Add friend
                  </Button>
                </form>
                <Issue text={friendError} />
                {remote.value.friends.map((friend) => (
                  <div className={styles.friendRow} key={friend.username}>
                    <button
                      type="button"
                      disabled={!friend.accepted}
                      onClick={() => {
                        setPeer(friend.username);
                        setGroup(null);
                        setGrouping(false);
                        setChatError(null);
                      }}
                    >
                      <strong>{friend.username}</strong>
                      <span className={styles.muted}>
                        {friend.accepted
                          ? friend.online
                            ? friend.game
                              ? `Playing Minecraft ${friend.game} in Rust`
                              : 'Online'
                            : 'Offline'
                          : friend.incoming
                            ? 'Friend request'
                            : 'Request sent'}
                      </span>
                    </button>
                    {!friend.accepted && friend.incoming && (
                      <Button
                        disabled={busy}
                        onClick={() => {
                          void act('friends.respond', { username: friend.username, accept: true });
                        }}
                      >
                        Accept
                      </Button>
                    )}
                    {!friend.accepted && friend.incoming && (
                      <Button
                        size="small"
                        disabled={busy}
                        onClick={() => {
                          void act('friends.respond', { username: friend.username, accept: false });
                        }}
                      >
                        Decline
                      </Button>
                    )}
                    {friend.accepted && (
                      <Button
                        size="small"
                        onClick={() => {
                          void act('friends.block', { username: friend.username });
                          setPeer(null);
                        }}
                      >
                        Block
                      </Button>
                    )}
                  </div>
                ))}
                <Button
                  onClick={() => {
                    setGrouping(true);
                    setChatError(null);
                  }}
                >
                  New group
                </Button>
                {remote.value.groups.map((item) => (
                  <Button
                    key={item.id}
                    onClick={() => {
                      setGroup(item.id);
                      setPeer(null);
                      setGrouping(false);
                      setMemberToAdd('');
                      setChatError(null);
                    }}
                  >
                    {item.name}
                  </Button>
                ))}
              </aside>
              <section>
                {grouping ? (
                  <form
                    className={styles.editorForm}
                    onSubmit={(e) => {
                      e.preventDefault();
                      void act<Group>('groups.create', { name: groupName.trim(), members }).then(
                        (created) => {
                          if (!created) return;
                          setPeer(null);
                          setGroup(created.id);
                          setGrouping(false);
                          setGroupName('');
                          setMembers([]);
                          setMemberToAdd('');
                        },
                      );
                    }}
                  >
                    <h3>Create a group</h3>
                    <input
                      className={forms.input}
                      required
                      maxLength={64}
                      aria-label="Group name"
                      placeholder="Group name"
                      value={groupName}
                      onChange={(e) => {
                        setGroupName(e.target.value);
                      }}
                    />
                    <p className={styles.muted}>
                      Add accepted friends now or after creating the group.
                    </p>
                    {acceptedFriends.map((friend) => (
                      <label key={friend.username}>
                        <input
                          type="checkbox"
                          checked={members.includes(friend.username)}
                          onChange={(e) => {
                            setMembers((current) =>
                              e.target.checked
                                ? [...current, friend.username]
                                : current.filter((name) => name !== friend.username),
                            );
                          }}
                        />
                        {friend.username}
                      </label>
                    ))}
                    <Button type="submit" disabled={busy || !groupName.trim()}>
                      Create group
                    </Button>
                  </form>
                ) : peer || group ? (
                  <>
                    <h3>{peer ?? selectedGroup?.name}</h3>
                    {selectedGroup?.canAddMembers && acceptedFriends.length > 0 && (
                      <form
                        className={styles.actions}
                        onSubmit={(event) => {
                          event.preventDefault();
                          void act('groups.add', {
                            id: selectedGroup.id,
                            username: memberToAdd,
                          }).then((added) => {
                            if (added) setMemberToAdd('');
                          });
                        }}
                      >
                        <select
                          className={forms.input}
                          aria-label="Friend to add to group"
                          value={memberToAdd}
                          onChange={(event) => setMemberToAdd(event.target.value)}
                        >
                          <option value="">Choose a friend</option>
                          {acceptedFriends.map((friend) => (
                            <option key={friend.username}>{friend.username}</option>
                          ))}
                        </select>
                        <Button type="submit" disabled={busy || !memberToAdd}>
                          Add to group
                        </Button>
                      </form>
                    )}
                    <div className={styles.messages} aria-live="polite">
                      {messages.map((message) => (
                        <article
                          key={message.id}
                          className={
                            message.sender === skyline.username ? styles.ownMessage : styles.message
                          }
                        >
                          <strong>{message.sender}</strong>
                          <p>{message.body}</p>
                          <time>{new Date(message.created).toLocaleTimeString()}</time>
                        </article>
                      ))}
                    </div>
                    <form
                      className={styles.actions}
                      onSubmit={(e) => {
                        e.preventDefault();
                        void send();
                      }}
                    >
                      <input
                        className={forms.input}
                        required
                        maxLength={2000}
                        aria-label="Chat message"
                        placeholder="Write a message"
                        value={draft}
                        onChange={(e) => {
                          setDraft(e.target.value);
                        }}
                      />
                      <Button type="submit" variant="primary" disabled={busy}>
                        Send
                      </Button>
                    </form>
                  </>
                ) : (
                  <div className={styles.intro}>
                    <h3>Your people, right here.</h3>
                    <p>Add a Skyline friend, accept an incoming request or choose a chat.</p>
                    <p className={styles.muted}>
                      {cloudAccountOrigin
                        ? 'Only accepted Skyline friends can message you. You can decline requests and block unwanted contact.'
                        : 'This development build uses the local Skyline service. Shared friends and chat are verified in the production package.'}
                    </p>
                  </div>
                )}
                <Issue text={chatError} />
              </section>
            </div>
          )}
          <Issue text={remote.error} />
        </Dialog>
      )}
    </>
  );
}
