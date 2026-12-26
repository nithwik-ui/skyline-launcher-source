// Stage the existing signed-distribution helper supplied by the builder.
// Never downloads or packages Minecraft jars, assets, worlds or credentials.
import { createHash } from 'node:crypto';
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { join } from 'node:path';
const expected = 'a9fd7eb56c53dbd3900de914b30975d4db60fb8d299d921e366f9a91e7a2bc4e';
const source = process.env.SKYLINE_RELEASE_HELPER;
if (!source)
  throw new Error(
    'Set SKYLINE_RELEASE_HELPER to the verified Horizon distribution-helper executable.',
  );
const bytes = readFileSync(source);
if (createHash('sha256').update(bytes).digest('hex') !== expected)
  throw new Error('The Horizon helper failed its pinned integrity check.');
const destination = fileURLToPath(new URL('../src-tauri/resources/', import.meta.url));
mkdirSync(join(destination, 'tools'), { recursive: true });
mkdirSync(join(destination, 'licenses'), { recursive: true });
copyFileSync(source, join(destination, 'tools/horizon-launcher.exe'));
copyFileSync(
  new URL('../LICENSE', import.meta.url),
  join(destination, 'licenses/Fenek-AGPL-3.0.txt'),
);
copyFileSync(
  new URL('../../engine/LICENSE', import.meta.url),
  join(destination, 'licenses/Horizon-LGPL-3.0.txt'),
);
writeFileSync(
  join(destination, 'licenses/NOTICE.txt'),
  `Skyline Launcher\nIncludes work by Fenek Launcher and Horizon contributors.\nFenek: https://github.com/fenekdeploy/launcher\nHorizon: https://github.com/horizon-rust/horizon\nCorresponding source and build instructions must accompany public releases under their licenses.\nNot an official Minecraft product; not approved by or associated with Mojang or Microsoft.\nThe installer contains native programs, not Minecraft game resources.\n`,
);
console.log('Staged verified native distribution helper and license notices.');
