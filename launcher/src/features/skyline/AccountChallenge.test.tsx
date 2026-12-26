import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { useAccountChallenge } from './AccountChallenge';
const origin = 'https://skylinelauncher.xyz';
function Harness({ base = origin }: { base?: string }) {
  const challenge = useAccountChallenge(base);
  return (
    <>
      {challenge.element}
      <output aria-label="May sign in">{String(challenge.ready)}</output>
    </>
  );
}
function send(
  frame: HTMLIFrameElement,
  type: string,
  extra: Record<string, unknown> = {},
  overrides: MessageEventInit = {},
) {
  const nonce = new URL(frame.src).searchParams.get('nonce');
  act(() =>
    window.dispatchEvent(
      new MessageEvent('message', {
        source: frame.contentWindow,
        origin,
        data: { type, nonce, ...extra },
        ...overrides,
      }),
    ),
  );
}
afterEach(() => vi.useRealTimers());
describe('Skyline hosted verification', () => {
  it('shows a loading state instead of a blank frame, then requires a verified token', () => {
    render(<Harness />);
    const frame = screen.getByTitle('Account verification') as HTMLIFrameElement;
    expect(frame).not.toBeVisible();
    expect(screen.getByText('Secure account verification')).toBeVisible();
    send(frame, 'skyline:challenge-ready');
    expect(frame).toBeVisible();
    expect(screen.getByLabelText('May sign in')).toHaveTextContent('false');
    send(frame, 'skyline:captcha', { token: 'fixture-token' });
    expect(screen.getByLabelText('May sign in')).toHaveTextContent('true');
    send(frame, 'skyline:captcha', { token: '' });
    expect(screen.getByLabelText('May sign in')).toHaveTextContent('false');
  });
  it('times out, offers retry and replaces the failed frame and nonce', () => {
    vi.useFakeTimers();
    render(<Harness />);
    const previous = screen.getByTitle('Account verification') as HTMLIFrameElement;
    act(() => vi.advanceTimersByTime(12001));
    expect(screen.getByText('Verification unavailable')).toBeVisible();
    expect(previous).not.toBeVisible();
    fireEvent.click(screen.getByRole('button', { name: 'Retry verification' }));
    const next = screen.getByTitle('Account verification') as HTMLIFrameElement;
    expect(next).not.toBe(previous);
    expect(new URL(next.src).searchParams.get('nonce')).not.toBe(
      new URL(previous.src).searchParams.get('nonce'),
    );
    send(previous, 'skyline:captcha', { token: 'stale-token' });
    expect(screen.getByLabelText('May sign in')).toHaveTextContent('false');
  });
  it('rejects messages from another origin, another window or a wrong nonce', () => {
    render(<Harness />);
    const frame = screen.getByTitle('Account verification') as HTMLIFrameElement;
    send(
      frame,
      'skyline:captcha',
      { token: 'fixture-token' },
      { origin: 'https://example.invalid' },
    );
    send(frame, 'skyline:captcha', { token: 'fixture-token' }, { source: window });
    send(frame, 'skyline:captcha', { token: 'fixture-token', nonce: 'wrong' });
    expect(frame).not.toBeVisible();
    expect(screen.getByLabelText('May sign in')).toHaveTextContent('false');
  });
  it('shows trusted host errors, clears the token and keeps sign-in blocked', () => {
    render(<Harness />);
    const frame = screen.getByTitle('Account verification') as HTMLIFrameElement;
    send(frame, 'skyline:captcha', { token: 'fixture-token' });
    send(frame, 'skyline:challenge-status', { message: 'The sender is being configured.' });
    expect(screen.getByText('The sender is being configured.')).toBeVisible();
    expect(frame).not.toBeVisible();
    expect(screen.getByLabelText('May sign in')).toHaveTextContent('false');
  });
  it('does not add a hosted check to the separate local development mode', () => {
    render(<Harness base="" />);
    expect(screen.queryByTitle('Account verification')).toBeNull();
    expect(screen.getByLabelText('May sign in')).toHaveTextContent('true');
  });
});
