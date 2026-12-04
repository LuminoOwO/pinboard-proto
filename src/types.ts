// Mirrors crates/pinboard-core (board.json).

export type Kind = "note" | "link" | "image" | "file" | "dir" | "folder";

export interface Pin {
  id: string;
  kind: Kind;
  x: number;
  y: number;
  w: number;
  h?: number;
  title?: string;
  text?: string;
  url?: string;
  path?: string;
  asset?: string;
  color?: string;
  parent?: string;
  folded?: boolean;
  inbox?: boolean;
  by?: string;
  created: number;
  updated: number;
}

export interface Edge {
  id: string;
  from: string;
  to: string;
  label?: string;
}

export interface Board {
  format: number;
  id: string;
  name: string;
  rev: number;
  created: number;
  updated: number;
  pins: Pin[];
  edges: Edge[];
  next: number;
}

export interface BoardSummary {
  id: string;
  name: string;
  pins: number;
  inbox: number;
  updated: number;
  default: boolean;
}

export interface NewPin {
  kind: Kind;
  title?: string;
  text?: string;
  url?: string;
  path?: string;
  asset?: string;
  color?: string;
  parent?: string;
  x?: number;
  y?: number;
  w?: number;
  h?: number;
}

export interface PinPatch {
  title?: string;
  text?: string;
  url?: string;
  path?: string;
  color?: string;
  x?: number;
  y?: number;
  w?: number;
  h?: number;
  inbox?: boolean;
}

export interface Change {
  board: Board;
  pin?: Pin | null;
}

export interface Removed {
  pins: Pin[];
  edges: Edge[];
}

export const COLORS = ["red", "blue", "green", "yellow", "purple", "grey"] as const;

// Same numbers as pinboard-core.
export const FOLDED_W = 200;
export const FOLDED_H = 120;
export const FOLDER_H = 320;
export const FOLDER_BAR = 34;
