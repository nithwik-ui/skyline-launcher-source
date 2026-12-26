import { useEffect, useId, useState } from 'react';
import { Button } from '../../components/Button';
import { Logo } from '../../components/Logo';
import { Notice } from '../../components/Notice';
import forms from '../../components/forms.module.css';
import type { AppSnapshot } from '../../lib/contracts';
import { StepCard } from './Welcome';
import { useSkyline } from '../skyline/context';
import { SkylineSignup, type SignupStep } from '../skyline/Signup';
import styles from './Welcome.module.css';
import native from '../skyline/Skyline.module.css';
import { cloudAccountOrigin, useAccountChallenge } from '../skyline/AccountChallenge';

export function WelcomeWho({ onNext }: { snapshot: AppSnapshot; onNext: () => void }) {
  const skyline = useSkyline();
  const captcha = useAccountChallenge();
  const [username, setUsername] = useState('');
  const [password, setPassword] = useState('');
  const [creating, setCreating] = useState(false);
  const [signingUp, setSigningUp] = useState(false);
  const [signupStep, setSignupStep] = useState<SignupStep>('details');
  const busy = skyline.busy || creating;
  const formId = useId();
  const suggested = skyline.selection?.username;
  useEffect(() => {
    if (!suggested) return;
    const timer = setTimeout(() => {
      setUsername((current) => current || suggested);
    }, 0);
    return () => {
      clearTimeout(timer);
    };
  }, [suggested]);
  const submit = async () => {
    if (skyline.username !== null) {
      onNext();
      return;
    }
    if (!captcha.ready) return;
    if (await skyline.signIn(username, password, captcha.token || undefined)) {
      setPassword('');
      onNext();
    }
    captcha.reset();
  };
  if (skyline.restoring && skyline.username === null) {
    return <StepCard at={1} foot={null}><p role="status">Opening your Skyline account…</p></StepCard>;
  }
  return (
    <StepCard
      at={1}
      preview={
        <aside className={native.authPreview}>
          <Logo />
          <strong>Your Skyline account</strong>
          <p>One unique username for your Rust clients, worlds and launcher profile.</p>
          <span className={native.chip}>Skyline · Native Rust</span>
        </aside>
      }
      foot={
        <Button
          variant="primary"
          className={[styles.push, styles.go].join(' ')}
          type="submit"
          form={formId}
          disabled={busy || (!signingUp && skyline.username === null && !captcha.ready)}
        >
          {busy
            ? signingUp
              ? 'Please wait…'
              : 'Signing in…'
            : skyline.username
              ? 'Continue'
              : signingUp
                ? signupStep === 'verify'
                  ? 'Verify and continue'
                  : 'Send verification code'
                : 'Sign in and continue'}
        </Button>
      }
    >
      <h2 className={styles.title}>
        {signingUp
          ? signupStep === 'verify'
            ? 'Verify your email'
            : 'Create your Skyline account'
          : 'Sign in to Skyline'}
      </h2>
      <p className={styles.lead}>
        {signingUp
          ? 'One account for the Skyline launcher and website.'
          : 'Use your Skyline username and password. The same account works on the website.'}
      </p>
      {signingUp ? (
        <SkylineSignup
          formId={formId}
          busy={busy}
          setBusy={setCreating}
          initialUsername={username}
          onStepChange={setSignupStep}
          onVerified={onNext}
        />
      ) : (
        <form
          id={formId}
          className={native.authForm}
          onSubmit={(e) => {
            e.preventDefault();
            void submit();
          }}
        >
          {skyline.username ? (
            <Notice tone="info">Signed in as {skyline.username}</Notice>
          ) : (
            <>
              <label>
                Skyline username
                <input
                  className={forms.input}
                  autoComplete="username"
                  autoCapitalize="none"
                  spellCheck={false}
                  required
                  minLength={3}
                  maxLength={16}
                  pattern="[A-Za-z0-9_]+"
                  value={username}
                  onChange={(e) => {
                    setUsername(e.target.value);
                  }}
                  disabled={skyline.busy}
                />
              </label>
              <label>
                Password
                <input
                  className={forms.input}
                  type="password"
                  autoComplete="current-password"
                  required
                  minLength={12}
                  maxLength={128}
                  value={password}
                  onChange={(e) => {
                    setPassword(e.target.value);
                  }}
                  disabled={skyline.busy}
                />
              </label>
              {captcha.element}
            </>
          )}
        </form>
      )}
      {!signingUp && skyline.error !== null && <Notice tone="danger">{skyline.error}</Notice>}
      <div className={native.actions}>
        <Button
          disabled={busy}
          onClick={() => {
            setSigningUp(!signingUp);
            setSignupStep('details');
            setPassword('');
            skyline.clearFeedback();
          }}
        >
          {signingUp ? 'Back to sign in' : 'Create a Skyline account'}
        </Button>
        {!signingUp && (
          <Button
            variant="ghost"
            onClick={() => {
              void skyline.openPage('recovery');
            }}
          >
            Forgot password?
          </Button>
        )}
      </div>
      {!cloudAccountOrigin && (!signingUp || signupStep === 'details') && (
        <p className={native.muted}>
          Local preview: verification uses local test codes. Skyline checks your account before
          continuing.
        </p>
      )}
    </StepCard>
  );
}
