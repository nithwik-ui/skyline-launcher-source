import { Button } from '../../components/Button';
import { Field } from '../../components/Field';
import { Notice } from '../../components/Notice';
import type { AppSnapshot, SettingsPatch, UpdateMode, UpdateChannel } from '../../lib/contracts';
import { ipc } from '../../lib/ipc';
import { useCommand } from '../../lib/useCommand';
import { UpdatePanel } from '../updates/UpdatePanel';
import { useSkyline } from './context';
import { defaultBuilds } from './versions';
import forms from '../../components/forms.module.css';
import styles from './Skyline.module.css';

export function SkylineUpdatesSettings({ snapshot }: { snapshot: AppSnapshot }) {
  const skyline = useSkyline();
  const save = useCommand((id: string, patch: SettingsPatch) => ipc.setAppSettings(patch, id));
  const check = useCommand(() => ipc.checkForUpdate());
  const catalog = useCommand(() => skyline.refresh());
  return (
    <>
      <section className={styles.intro}>
        <h3>Launcher updates</h3>
        {snapshot.update.installKind === 'store' ? (
          <p>Microsoft Store delivers updates to this copy of Skyline Launcher.</p>
        ) : (
          <>
            <p>Receive Skyline improvements, fixes and release notes through the launcher.</p>
            {!snapshot.update.configured && (
              <Notice tone="info">
                Skyline’s signed update feed is being prepared for the first production release.
                Automatic installation is unavailable in this build.
              </Notice>
            )}
            <div className={styles.editorForm}>
              <Field label="Update preference">
                {(props) => (
                  <select
                    {...props}
                    className={forms.select}
                    value={snapshot.settings.updateMode}
                    disabled={save.pending}
                    onChange={(event) => {
                      void save.run({ updateMode: event.target.value as UpdateMode });
                    }}
                  >
                    <option value="auto">Download updates automatically</option>
                    <option value="notify">Notify me before downloading</option>
                    <option value="off">Turn off automatic checks</option>
                  </select>
                )}
              </Field>
              <Field label="Release channel">
                {(props) => (
                  <select
                    {...props}
                    className={forms.select}
                    value={snapshot.settings.updateChannel}
                    disabled={save.pending}
                    onChange={(event) => {
                      void save.run({ updateChannel: event.target.value as UpdateChannel });
                    }}
                  >
                    <option value="stable">Stable</option>
                    <option value="beta">Beta · preview releases</option>
                  </select>
                )}
              </Field>
            </div>
            <div className={styles.actions}>
              <Button
                disabled={!snapshot.update.configured || check.pending || skyline.busy}
                onClick={() => {
                  void check.run();
                }}
              >
                {check.pending ? 'Checking…' : 'Check for launcher updates'}
              </Button>
            </div>
            <p className={styles.muted}>
              Downloaded updates are verified before installation. Finish playing before restarting
              the launcher to update.
            </p>
            <UpdatePanel update={snapshot.update} />
            {(save.error || check.error) && (
              <Notice tone="danger">{save.error ?? check.error}</Notice>
            )}
          </>
        )}
      </section>
      <section className={styles.intro}>
        <h3>Rust game builds</h3>
        <p>
          {defaultBuilds(skyline.versions).length} Minecraft versions are represented in the current
          native-build catalog. Individual nightly revisions remain available in advanced version
          options.
        </p>
        <p>
          Game builds install separately. A new Minecraft Java release needs a matching native Rust
          port before Skyline can offer it for play.
        </p>
        <Button
          disabled={catalog.pending || skyline.busy}
          onClick={() => {
            void catalog.run();
          }}
        >
          {catalog.pending ? 'Refreshing…' : 'Refresh available Rust builds'}
        </Button>
        <p className={styles.muted}>
          Keep the previous installation and world backup when trying a newer engine. Native mods
          must match its SDK.
        </p>
        {(catalog.error || skyline.error) && (
          <Notice tone="danger">{catalog.error ?? skyline.error}</Notice>
        )}
      </section>
    </>
  );
}
