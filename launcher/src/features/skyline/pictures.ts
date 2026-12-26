import { INSTALL_ICONS, type InstallIconKey } from '../instances/icons/art';
export function pictureKey(value: string | null | undefined): InstallIconKey {
  return value && Object.hasOwn(INSTALL_ICONS, value) ? (value as InstallIconKey) : 'grass_block';
}
