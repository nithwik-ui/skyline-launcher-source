import { createContext, useContext } from 'react';
import type { SkylineState } from './Skyline';
export const Context = createContext<SkylineState | null>(null);
export function useSkyline(): SkylineState {
  const state = useContext(Context);
  if (state === null) throw new Error('Skyline provider is missing');
  return state;
}
