// Run before building a public installer. This audit never deploys or creates accounts.
// Endpoint configuration alone is insufficient: the native account transport must
// actually be migrated away from the PC-only service before distribution.
import { readFileSync } from 'node:fs';

const runtime = readFileSync(
  new URL('../src-tauri/src/skyline/runtime.rs', import.meta.url),
  'utf8',
);
const commands = readFileSync(new URL('../src-tauri/src/skyline/mod.rs', import.meta.url), 'utf8');
const transport = readFileSync(
  new URL('../src-tauri/src/skyline/account_transport.rs', import.meta.url),
  'utf8',
);
const build = readFileSync(new URL('../src-tauri/build.rs', import.meta.url), 'utf8');
const capability = JSON.parse(
  readFileSync(new URL('../src-tauri/capabilities/default.json', import.meta.url), 'utf8'),
);
const blockers = [];
const packageVersion = JSON.parse(
  readFileSync(new URL('../package.json', import.meta.url), 'utf8'),
).version;
const nativeManifest = readFileSync(
  new URL('../src-tauri/Cargo.toml', import.meta.url),
  'utf8',
).replaceAll('\r\n', '\n');
const product = JSON.parse(
  readFileSync(new URL('../src-tauri/tauri.production.conf.json', import.meta.url), 'utf8'),
);
if (
  product.version !== packageVersion ||
  !nativeManifest.includes(`\nversion = "${packageVersion}"\n`)
)
  blockers.push('Skyline package, native and installer versions must match.');
const publicKey = readFileSync(
  new URL('../build/skyline-update.pub', import.meta.url),
  'utf8',
).trim();
if (process.env.LAUNCHER_UPDATE_PUBKEY?.trim() !== publicKey)
  blockers.push('Set LAUNCHER_UPDATE_PUBKEY to Skyline’s own public release key.');
if (process.env.LAUNCHER_UPDATE_URL !== 'https://skylinelauncher.xyz/updates')
  blockers.push('Set the Skyline HTTPS update feed origin.');
const endpoint = process.env.SKYLINE_API_URL;
try {
  const url = new URL(endpoint ?? '');
  if (
    url.protocol !== 'https:' ||
    url.username ||
    url.password ||
    url.search ||
    url.hash ||
    /^(localhost|127\.|0\.|\[::1\]$)/i.test(url.hostname)
  ) {
    blockers.push(
      'SKYLINE_API_URL must be the deployed HTTPS API URL, without credentials, query or fragment.',
    );
  }
} catch {
  blockers.push('SKYLINE_API_URL has not been set to a deployed HTTPS API.');
}
if (
  !runtime.includes('return super::account_transport::post(path, body, token)') ||
  !runtime.includes('#[cfg(debug_assertions)]\nfn local_api') ||
  !runtime.includes('#[cfg(not(debug_assertions))]\nfn local_api') ||
  !transport.includes('.https_only(true)') ||
  !transport.includes('Policy::none()')
)
  blockers.push(
    'The native account cloud transport or release-only local-account guard is missing.',
  );
if (process.env.VITE_SKYLINE_API_URL !== endpoint)
  blockers.push('SKYLINE_API_URL and VITE_SKYLINE_API_URL must name the same account origin.');
if (/Local preview|local test codes/i.test(commands)) {
  blockers.push('The native account flow still identifies itself as local test authentication.');
}
for (const name of ['check', 'code', 'verify', 'resend']) {
  const command = `skyline_signup_${name}`;
  const permission = `allow-${command.replaceAll('_', '-')}`;
  if (!build.includes(`"${command}"`) || !capability.permissions.includes(permission)) {
    blockers.push(`Missing explicit main-window permission registration: ${command}.`);
  }
}
if (blockers.length) {
  console.error(
    'Skyline public installer blocked:\n' + blockers.map((value) => `- ${value}`).join('\n'),
  );
  process.exitCode = 1;
} else {
  console.log(
    'Production transport preflight passed. This does not certify email delivery, game performance, signing or deployment.',
  );
}
