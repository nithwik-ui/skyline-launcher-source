import { useState, type ComponentProps } from 'react';
import { Screen } from '../../components/Screen';
import { Button } from '../../components/Button';
import { Notice } from '../../components/Notice';
import { Field } from '../../components/Field';
import { Segmented } from '../../components/Segmented';
import forms from '../../components/forms.module.css';
import { ipc } from '../../lib/ipc';
import { LANGUAGES, numberLocale, strings } from '../../lib/strings';
import { useCommand } from '../../lib/useCommand';
import type { SettingsPatch, Theme } from '../../lib/contracts';
import original from '../settings/SettingsView.module.css';
import { useSkyline } from './context';
import styles from './Skyline.module.css';
import { SkylineUpdatesSettings } from './UpdatesSettings';
import { cloudAccountOrigin } from './AccountChallenge';

const themes: Theme[] = ['system', 'light', 'dark'];
export function SkylineSettings({
  snapshot,
}: ComponentProps<typeof import('../settings/SettingsView').SettingsView>) {
  const t = strings.settings;
  const skyline = useSkyline();
  const [section, setSection] = useState('General');
  const update = useCommand((id: string, patch: SettingsPatch) => ipc.setAppSettings(patch, id));
  const labels = {
    General: t.sections.general,
    Game: t.sections.game,
    Updates: strings.updates.settings.title,
    Account: strings.nav.account,
    Privacy: t.sections.privacy,
  };
  const sections = ['General', 'Game', 'Updates', 'Account', 'Privacy'] as const;
  return (
    <Screen title={t.title}>
      <div className={original.layout}>
        <nav className={original.subnav} aria-label={t.sectionsLabel}>
          {sections.map((name) => (
            <button
              key={name}
              type="button"
              role="tab"
              aria-selected={section === name}
              className={original.tab}
              onClick={() => {
                setSection(name);
              }}
            >
              {labels[name]}
            </button>
          ))}
        </nav>
        <div className={original.content}>
          {section === 'Updates' && <SkylineUpdatesSettings snapshot={snapshot} />}
          {section === 'General' && (
            <section className={styles.intro}>
              <h3>{new Intl.ListFormat(numberLocale()).format([t.theme, t.sections.language])}</h3>
              <div className={styles.editorForm}>
                <Field label={t.theme}>
                  {() => (
                    <Segmented
                      label={t.theme}
                      value={snapshot.settings.theme}
                      options={themes.map((value) => ({
                        value,
                        label: t.themes[value],
                      }))}
                      pending={update.pending}
                      onChange={(theme) => {
                        void update.run({ theme });
                      }}
                    />
                  )}
                </Field>
                <Field label={t.sections.language}>
                  {(props) => (
                    <select
                      {...props}
                      className={forms.select}
                      value={snapshot.settings.language}
                      aria-busy={update.pending || undefined}
                      onChange={(e) => {
                        if (!update.pending) void update.run({ language: e.target.value });
                      }}
                    >
                      {LANGUAGES.map((item) => (
                        <option key={item.tag} value={item.tag}>
                          {item.name}
                        </option>
                      ))}
                    </select>
                  )}
                </Field>
              </div>
            </section>
          )}
          {section === 'Game' && (
            <section className={styles.intro}>
              <h3>Launch behavior</h3>
              <p>
                Choose an installation and press Play. Select singleplayer or multiplayer inside
                Minecraft.
              </p>
              <p>The launcher hides when the game opens and returns when the game closes.</p>
              <p>Video, controls and world settings are changed inside the game.</p>
              {skyline.selected === '26.4' && (
                <Notice tone="info">
                  This Rust build is experimental. Keep a backup before opening older worlds.
                </Notice>
              )}
            </section>
          )}
          {section === 'Account' && (
            <section className={styles.intro}>
              <h3>{skyline.username}</h3>
              <p>Your verified Skyline account is used when you play.</p>
              <div className={styles.actions}>
                <Button
                  onClick={() => {
                    void skyline.openPage('account');
                  }}
                >
                  Manage account on website
                </Button>
                <Button
                  disabled={skyline.busy}
                  onClick={() => {
                    void skyline.signOut();
                  }}
                >
                  Sign out
                </Button>
              </div>
            </section>
          )}
          {section === 'Privacy' && (
            <section className={styles.intro}>
              <h3>Your data</h3>
              <p>World imports create separate copies. Existing saves are preserved.</p>
              <p>
                {cloudAccountOrigin
                  ? 'Your Skyline profile and preferences use the shared account service. Your ordinary game worlds remain on this computer.'
                  : 'This desktop preview uses the local account service. Shared accounts are verified in the production package.'}
              </p>
              <div className={styles.actions}>
                <Button
                  onClick={() => {
                    void skyline.openPage('privacy');
                  }}
                >
                  Privacy policy
                </Button>
                <Button
                  onClick={() => {
                    void skyline.openPage('terms');
                  }}
                >
                  Terms of use
                </Button>
              </div>
            </section>
          )}
          {update.error && <Notice tone="danger">{update.error}</Notice>}
        </div>
      </div>
    </Screen>
  );
}
