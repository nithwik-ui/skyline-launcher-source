import { invoke } from '@tauri-apps/api/core';

export interface Installation {
  id: string;
  name: string;
  version: string;
  picture: string;
  created: number;
}
export interface World {
  id: string;
  name: string;
  source: string;
  version: string | null;
}
export interface Server {
  id: string;
  name: string;
  address: string;
  description: string;
  owner: string;
  nickname?: string | null;
}
export interface Friend {
  username: string;
  accepted: boolean;
  incoming: boolean;
  online: boolean;
  game?: string | null;
}
export interface Message {
  id: number;
  sender: string;
  body: string;
  created: number;
}
export interface Group {
  canAddMembers: boolean;
  id: string;
  name: string;
}
export const data = <T>(action: string, payload: Record<string, unknown> = {}): Promise<T> =>
  invoke<T>('skyline_data', { action, payload });
export const problem = (error: unknown) =>
  typeof error === 'string'
    ? error
    : error instanceof Error
      ? error.message
      : 'Skyline could not complete this request.';
