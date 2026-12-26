import { useEffect, useId, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { Button } from '../../components/Button';
import { Field } from '../../components/Field';
import { Notice } from '../../components/Notice';
import forms from '../../components/forms.module.css';
import { useSkyline } from './context';
import styles from './Skyline.module.css';
import { useAccountChallenge } from './AccountChallenge';

export type SignupStep = 'details' | 'verify';
interface Challenge {
  email: string;
  localTest: boolean;
  retryAfterSeconds?: number;
}
interface Props {
  formId: string;
  busy: boolean;
  setBusy: (busy: boolean) => void;
  onStepChange: (step: SignupStep) => void;
  onVerified: () => void;
  initialUsername: string;
}
const describe = (error: unknown) => (error instanceof Error ? error.message : String(error));
const lowercaseUsername = (name: string) => name.replace(/[A-Z]/g, (letter) => letter.toLowerCase());

export function SkylineSignup({
  formId,
  busy,
  setBusy,
  onStepChange,
  onVerified,
  initialUsername,
}: Props) {
  const skyline = useSkyline();
  const captcha = useAccountChallenge();
  const [step, setStep] = useState<SignupStep>('details');
  const [username, setUsername] = useState(() => lowercaseUsername(initialUsername));
  const [email, setEmail] = useState('');
  const [password, setPassword] = useState('');
  const [showPassword, setShowPassword] = useState(false);
  const [terms, setTerms] = useState(false);
  const [challenge, setChallenge] = useState<Challenge | null>(null);
  const [code, setCode] = useState('');
  const [testCode, setTestCode] = useState<string | null>(null);
  const [retryAt, setRetryAt] = useState(0);
  const [now, setNow] = useState(Date.now);
  const [error, setError] = useState<string | null>(null);
  const [availability, setAvailability] = useState<{ name: string; available: boolean | null }>({
    name: '',
    available: null,
  });
  const hintId = useId();
  const termsId = useId();
  const codeInput = useRef<HTMLInputElement>(null);
  const name = username.trim();
  const validName = /^[a-z0-9_]{3,16}$/.test(name);

  useEffect(() => {
    if (!validName || step !== 'details') return;
    let current = true;
    const timer = setTimeout(() => {
      void invoke<{ available: boolean }>('skyline_signup_check', { username: name }).then(
        (result) => {
          if (current) setAvailability({ name, available: result.available });
        },
        () => {
          if (current) setAvailability({ name, available: null });
        },
      );
    }, 350);
    return () => {
      current = false;
      clearTimeout(timer);
    };
  }, [name, validName, step]);
  useEffect(() => {
    if (step !== 'verify') return;
    codeInput.current?.focus();
    const timer = setInterval(() => {
      setNow(Date.now());
    }, 1000);
    return () => {
      clearInterval(timer);
    };
  }, [step]);

  const changeStep = (next: SignupStep) => {
    setStep(next);
    onStepChange(next);
    skyline.clearFeedback();
    setError(null);
  };
  const received = (next: Challenge) => {
    setChallenge(next);
    const time = Date.now();
    setNow(time);
    setRetryAt(time + (next.retryAfterSeconds ?? 45) * 1000);
    setCode('');
    setTestCode(null);
  };
  const submit = async () => {
    if (busy) return;
    setError(null);
    skyline.clearFeedback();
    if (step === 'verify' && challenge) {
      if (await skyline.verifySignUp(challenge.email, code)) onVerified();
      return;
    }
    if (availability.name === name && availability.available === false) {
      setError('That username is already taken. Choose another.');
      return;
    }
    if (!captcha.ready) {
      setError('Complete the account verification check first.');
      return;
    }
    setBusy(true);
    try {
      const next = await invoke<Challenge>('skyline_signup_code', {
        username: name,
        email: email.trim(),
        password,
        terms,
        captchaToken: captcha.token || undefined,
      });
      setPassword('');
      received(next);
      changeStep('verify');
    } catch (error) {
      setError(describe(error));
    } finally {
      captcha.reset();
      setBusy(false);
    }
  };
  const resend = async () => {
    if (busy || !challenge || retryAt > now) return;
    if (!captcha.ready) {
      setError('Complete the account verification check first.');
      return;
    }
    setBusy(true);
    setError(null);
    skyline.clearFeedback();
    try {
      received(
        await invoke<Challenge>('skyline_signup_resend', {
          email: challenge.email,
          captchaToken: captcha.token || undefined,
        }),
      );
    } catch (error) {
      setError(describe(error));
    } finally {
      captcha.reset();
      setBusy(false);
    }
  };
  const showTestCode = async () => {
    if (busy || !challenge?.localTest) return;
    setBusy(true);
    setError(null);
    try {
      const result = await invoke<{ code: string | null; localTest: boolean }>(
        'skyline_signup_test_code',
        { email: challenge.email },
      );
      if (!result.localTest || !result.code)
        throw new Error('No active test code. Request another code.');
      setTestCode(result.code);
    } catch (error) {
      setError(describe(error));
    } finally {
      setBusy(false);
    }
  };
  const hint = !validName
    ? '3–16 lowercase letters, numbers or underscores.'
    : availability.name !== name
      ? 'Checking username…'
      : availability.available === true
        ? 'This username is available.'
        : availability.available === false
          ? 'This username is already taken.'
          : 'Your username will be checked when you continue.';
  const remaining = Math.max(0, Math.ceil((retryAt - now) / 1000));

  return (
    <form
      id={formId}
      className={styles.authForm}
      onSubmit={(event) => {
        event.preventDefault();
        void submit();
      }}
      aria-busy={busy}
    >
      {step === 'details' ? (
        <>
          <div className={styles.authSignupFields}>
            <div className={styles.authUsername}>
              <Field label="Skyline username">
                {(props) => (
                  <input
                    {...props}
                    className={forms.input}
                    name="username"
                    autoComplete="username"
                    autoCapitalize="none"
                    spellCheck={false}
                    required
                    minLength={3}
                    maxLength={16}
                    pattern="[a-z0-9_]+"
                    value={username}
                    disabled={busy}
                    aria-describedby={hintId}
                    onChange={(event) => {
                      setUsername(lowercaseUsername(event.target.value));
                    }}
                  />
                )}
              </Field>
              <p id={hintId} className={styles.muted} aria-live="polite">
                {hint}
              </p>
            </div>
            <Field label="Email address">
              {(props) => (
                <input
                  {...props}
                  className={forms.input}
                  type="email"
                  name="email"
                  autoComplete="email"
                  required
                  maxLength={254}
                  value={email}
                  disabled={busy}
                  onChange={(event) => {
                    setEmail(event.target.value);
                  }}
                />
              )}
            </Field>
          </div>
          <Field
            label="Password"
            hint="Use 12–128 characters. A longer password or passphrase is welcome."
          >
            {(props) => (
              <div className={styles.authPassword}>
                <input
                  {...props}
                  className={forms.input}
                  name="password"
                  type={showPassword ? 'text' : 'password'}
                  autoComplete="new-password"
                  placeholder="At least 12 characters"
                  required
                  minLength={12}
                  maxLength={128}
                  value={password}
                  disabled={busy}
                  onChange={(event) => {
                    setPassword(event.target.value);
                  }}
                />
                <Button
                  variant="ghost"
                  disabled={busy}
                  aria-pressed={showPassword}
                  aria-label={showPassword ? 'Hide password' : 'Show password'}
                  onClick={() => {
                    setShowPassword(!showPassword);
                  }}
                >
                  {showPassword ? 'Hide' : 'Show'}
                </Button>
              </div>
            )}
          </Field>
          <div className={styles.authTerms}>
            <input
              id={termsId}
              name="terms"
              type="checkbox"
              required
              checked={terms}
              disabled={busy}
              onChange={(event) => {
                setTerms(event.target.checked);
              }}
            />
            <label htmlFor={termsId}>I accept Skyline’s terms of use and privacy policy.</label>
          </div>
          <div className={styles.authLegal}>
            <Button
              variant="ghost"
              size="small"
              onClick={() => {
                void skyline.openPage('terms');
              }}
            >
              Terms of use
            </Button>
            <Button
              variant="ghost"
              size="small"
              onClick={() => {
                void skyline.openPage('privacy');
              }}
            >
              Privacy policy
            </Button>
          </div>
        </>
      ) : (
        <>
          <p>
            Enter the complete code from the latest email sent to <strong>{challenge?.email}</strong>.
          </p>
          <Field label="Verification code">
            {(props) => (
              <input
                {...props}
                ref={codeInput}
                className={forms.input}
                name="code"
                inputMode="numeric"
                autoComplete="one-time-code"
                pattern="[0-9]{6,10}"
                required
                minLength={6}
                maxLength={10}
                value={code}
                disabled={busy}
                onChange={(event) => {
                  setCode(event.target.value.replace(/\D/g, '').slice(0, 10));
                }}
              />
            )}
          </Field>
          <div className={styles.actions}>
            <Button
              disabled={busy || remaining > 0}
              onClick={() => {
                void resend();
              }}
            >
              {remaining > 0 ? `Resend code in ${String(remaining)}s` : 'Resend code'}
            </Button>
            <Button
              variant="ghost"
              disabled={busy}
              onClick={() => {
                changeStep('details');
              }}
            >
              Change details
            </Button>
          </div>
          {challenge?.localTest && (
            <Notice tone="info">
              <div className={styles.authTestCode}>
                <span>Local test mode. No email is sent.</span>
                <Button
                  size="small"
                  disabled={busy}
                  onClick={() => {
                    void showTestCode();
                  }}
                >
                  Show test code
                </Button>
                {testCode && <output aria-label="Local verification code">{testCode}</output>}
              </div>
            </Notice>
          )}
        </>
      )}
      {captcha.element}
      {(error || skyline.error) && <Notice tone="danger">{error ?? skyline.error}</Notice>}
    </form>
  );
}
