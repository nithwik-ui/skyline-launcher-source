import { useCallback, useEffect, useRef, useState } from 'react';
import { Button } from '../../components/Button';
import { Icon } from '../../components/Icon';
import styles from './AccountChallenge.module.css';

export const cloudAccountOrigin = import.meta.env.VITE_SKYLINE_API_URL as string | undefined;

/** The captcha runs on Skyline's HTTPS origin. No launcher command permissions
 * are granted to this frame, and no password or account token is sent to it. */
export function useAccountChallenge(origin = cloudAccountOrigin) {
  const frame = useRef<HTMLIFrameElement>(null);
  const [nonce, setNonce] = useState(() => crypto.randomUUID());
  const [token, setToken] = useState('');
  const [status, setStatus] = useState('');
  const [phase, setPhase] = useState<'loading' | 'ready' | 'error'>('loading');
  const base = origin ? new URL(origin).origin : null;
  useEffect(() => {
    if (!base) return;
    const timeout = window.setTimeout(() => {
      setToken('');
      setPhase('error');
      setStatus('Could not reach account verification. Check your connection and try again.');
    }, 12000);
    const receive = (event: MessageEvent) => {
      if (
        event.origin !== base ||
        event.source !== frame.current?.contentWindow ||
        event.data?.nonce !== nonce
      )
        return;
      if (event.data.type === 'skyline:challenge-ready') {
        clearTimeout(timeout);
        setPhase('ready');
        setStatus('');
      }
      if (
        event.data.type === 'skyline:captcha' &&
        typeof event.data.token === 'string' &&
        event.data.token.length <= 3000
      ) {
        clearTimeout(timeout);
        setToken(event.data.token);
        setPhase('ready');
        setStatus('');
      }
      if (
        event.data.type === 'skyline:challenge-status' &&
        typeof event.data.message === 'string'
      ) {
        clearTimeout(timeout);
        setToken('');
        setPhase('error');
        setStatus(event.data.message.slice(0, 200));
      }
    };
    window.addEventListener('message', receive);
    return () => {
      clearTimeout(timeout);
      window.removeEventListener('message', receive);
    };
  }, [base, nonce]);
  const retry = useCallback(() => {
    setToken('');
    setStatus('');
    setPhase('loading');
    setNonce(crypto.randomUUID());
  }, []);
  const reset = useCallback(() => {
    setToken('');
    if (base)
      frame.current?.contentWindow?.postMessage({ type: 'skyline:captcha-reset', nonce }, base);
  }, [base, nonce]);
  const source = base
    ? `${base}/desktop/challenge/?${new URLSearchParams({ nonce, parent: location.origin }).toString()}`
    : null;
  const element = source ? (
    <div className={`skyline-account-challenge ${styles.panel}`} data-state={phase}>
      <iframe
        key={nonce}
        ref={frame}
        className={styles.frame}
        hidden={phase !== 'ready'}
        src={source}
        title="Account verification"
        referrerPolicy="no-referrer"
      />
      {phase !== 'ready' && (
        <div className={styles.message}>
          <Icon name="shield" size={22} />
          <div>
            <strong>
              {phase === 'loading' ? 'Secure account verification' : 'Verification unavailable'}
            </strong>
            <p role="status" aria-live="polite">
              {status || 'Loading the Skyline verification check…'}
            </p>
          </div>
        </div>
      )}
      {phase === 'error' && (
        <Button type="button" onClick={retry}>
          Retry verification
        </Button>
      )}
    </div>
  ) : null;
  return {
    element,
    token,
    reset,
    required: Boolean(base),
    ready: !base || (phase === 'ready' && Boolean(token)),
  };
}
