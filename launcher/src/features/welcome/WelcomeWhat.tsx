import { Button } from '../../components/Button';
import { Icon } from '../../components/Icon';
import { Notice } from '../../components/Notice';
import type { AppSnapshot } from '../../lib/contracts';
import { StepCard, type WelcomeNext } from './Welcome';
import { NativeVersions, SkylineProgress } from '../skyline/Skyline';
import { useSkyline } from '../skyline/context';
import styles from './Welcome.module.css';

export function WelcomeWhat({
  finishing,
  finishError,
  onBack,
  onDone,
}: {
  snapshot: AppSnapshot;
  finishing: boolean;
  finishError: string | null;
  onBack: () => void;
  onDone: (next: WelcomeNext) => void;
}) {
  const skyline = useSkyline();
  const version = skyline.versions.find((item) => item.id === skyline.selected);
  return (
    <StepCard
      at={2}
      foot={
        <>
          <Button onClick={onBack} disabled={finishing || skyline.busy}>
            <Icon name="back" size={18} />
            Back
          </Button>
          <Button
            variant="primary"
            className={[styles.push, styles.go].join(' ')}
            disabled={finishing || skyline.busy}
            onClick={() => {
              onDone({ kind: 'create' });
            }}
          >
            Open launcher
          </Button>
        </>
      }
    >
      <h2 className={styles.title}>Choose your Rust version, {skyline.username}.</h2>
      <p className={styles.lead}>
        Select a version and download it. Press Play when it’s installed. If Skyline needs matching Minecraft files, it prepares them during the first launch.
      </p>
      <NativeVersions />
      {version && (version.ready || version.installed) && !skyline.operation && (
        <Button variant="primary" disabled={skyline.busy} onClick={() => void skyline.play()}>
          <Icon name="play" size={18} /> Play
        </Button>
      )}
      <SkylineProgress />
      {skyline.message && !skyline.operation && <p role="status">{skyline.message}</p>}
      <Button
        variant="ghost"
        onClick={() => {
          void skyline.refresh();
        }}
      >
        Refresh Rust versions
      </Button>
      {finishError !== null && <Notice tone="danger">{finishError}</Notice>}
      {skyline.error !== null && <Notice tone="danger">{skyline.error}</Notice>}
    </StepCard>
  );
}
