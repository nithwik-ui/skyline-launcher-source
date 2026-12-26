import { defaultBuilds, versionLabel } from './versions';
import { useState } from 'react';
import { Button } from '../../components/Button';
import { Icon } from '../../components/Icon';
import { Field } from '../../components/Field';
import { InstanceTile } from '../../components/InstanceTile';
import { IconPicks } from '../instances/IconPicks';
import type { InstallIconKey } from '../instances/icons/art';
import forms from '../../components/forms.module.css';
import original from '../instances/InstallationsStart.module.css';
import { useSkyline } from './context';
import styles from './Skyline.module.css';
import { pictureKey } from './pictures';

export function InstallationEditor({ onManage }: { onManage: () => void }) {
  const skyline = useSkyline();
  const [name, setName] = useState('My installation');
  const [picture, setPicture] = useState<InstallIconKey | null>(null);
  const chosen = skyline.versions.find((v) => v.id === skyline.selected);
  return (
    <div className={original.screen}>
      {skyline.instances.length > 0 && (
        <div className={styles.library}>
          {skyline.instances.map((instance) => (
            <button
              type="button"
              key={instance.id}
              className={[
                styles.libraryCard,
                instance.id === skyline.installation ? styles.selected : '',
              ].join(' ')}
              onClick={() => {
                skyline.chooseInstallation(instance);
              }}
            >
              <InstanceTile
                id={instance.id}
                size={40}
                look={{ kind: 'art', key: pictureKey(instance.picture), ground: null }}
              />
              <span>
                <strong>{instance.name}</strong>
                <span className={styles.muted}>
                  {skyline.versions.find((v) => v.id === instance.version)?.title ??
                    instance.version}
                </span>
              </span>
            </button>
          ))}
        </div>
      )}
      <div className={original.ways}>
        <section className={original.quick}>
          <div className={original.latest}>
            <InstanceTile
              id="skyline-current"
              size={56}
              look={{ kind: 'art', key: 'grass_block', ground: null }}
            />
            <div>
              <h3 className={original.latestTitle}>Play Minecraft</h3>
              <p className={original.muted}>Choose a Rust version. Your worlds are managed in the game.</p>
            </div>
          </div>
          <SkylineVersionPicker />
          <div className={original.quickActions}>
            <Button variant="primary" size="large"
              disabled={skyline.busy || !chosen || !(chosen.ready || chosen.installed || chosen.downloadable)}
              onClick={() => {
                if (chosen?.ready || chosen?.installed) void skyline.play();
                else void skyline.install();
              }}>
              <Icon name={chosen?.ready || chosen?.installed ? 'play' : 'downloads'} size={20} />
              {chosen?.ready || chosen?.installed ? 'Play' : 'Download'}
            </Button>
            <Button onClick={onManage}>Manage versions</Button>
          </div>
        </section>
        <details>
          <summary>Create a separate installation (optional)</summary>
        <form
          className={original.own}
          onSubmit={(event) => {
            event.preventDefault();
            void skyline.createInstallation(name, picture ?? 'snowy_grass');
          }}
        >
          <div className={original.ownHead}>
            <InstanceTile
              id="skyline-new"
              size={56}
              look={{ kind: 'art', key: picture ?? 'snowy_grass', ground: null }}
            />
            <span className={original.ownTitles}>
              <h3 className={original.ownTitle}>Your own installation</h3>
              <span className={original.muted}>A Rust version, your own name and picture</span>
            </span>
          </div>
          <div className={original.fields}>
            <Field label="Name">
              {(props) => (
                <input
                  {...props}
                  className={forms.input}
                  required
                  maxLength={64}
                  value={name}
                  disabled={skyline.busy}
                  onChange={(event) => {
                    setName(event.target.value);
                  }}
                />
              )}
            </Field>
          </div>
          <div className={styles.engineLine}>
            <Icon name="check" size={18} />
            <strong>Native Rust</strong>
            <span>Compatible native mods are managed in Mods.</span>
          </div>
          <IconPicks auto="snowy_grass" value={picture} onChange={setPicture} />
          <div className={original.actions}>
            <Button
              type="submit"
              variant="primary"
              size="large"
              disabled={skyline.busy || !chosen}
            >
              <Icon name="plus" size={18} />
              Create installation
            </Button>
            <Button size="large" onClick={onManage} title="Manage Rust downloads">
              <Icon name="downloads" size={18} />
            </Button>
            <span className={original.takes}>
              {chosen?.ready ? 'Ready to play · Native Rust' : 'Matching game files needed'}
            </span>
          </div>
        </form>
        </details>
      </div>
    </div>
  );
}

export function SkylineVersionPicker({ multiplayer = false }: { multiplayer?: boolean }) {
  const skyline = useSkyline();
  const versions = defaultBuilds(
    skyline.versions.filter((version) => !multiplayer || !version.singleplayerOnly),
    skyline.selected,
  ).filter((version) => version.ready || version.installed || version.downloadable);
  const selected = versions.some((version) => version.id === skyline.selected) ? skyline.selected : '';
  return (
    <Field label={multiplayer ? 'Server game version' : 'Game version'}>
      {(props) => (
        <select {...props} className={forms.select} value={selected}
          disabled={skyline.busy || versions.length === 0}
          onChange={(event) => skyline.select(event.target.value)}>
          {!selected && <option value="" disabled>
            {versions.length > 0 ? 'Choose a version' : skyline.catalogLoading ? 'Loading versions…' : 'No versions available'}
          </option>}
          {versions.map((version) => (
            <option key={version.id} value={version.id}>{versionLabel(version)}</option>
          ))}
        </select>
      )}
    </Field>
  );
}
