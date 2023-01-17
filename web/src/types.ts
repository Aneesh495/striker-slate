export type Seat = "South" | "East" | "North" | "West";
export type Team = "White" | "Black";
export type PieceColor = "White" | "Black" | "Queen";

export type GameMode =
  | "local-hot-seat"
  | "private-online-pvp"
  | "solo-pve"
  | "training-puzzle"
  | "bot-vs-bot";

export type RulesProfileKind =
  | "icf-official"
  | "casual-freestyle"
  | "casual-fast"
  | "training-puzzle";

export type BotDifficulty = "novice" | "club" | "master" | "grandmaster";

export interface PieceView {
  id: number;
  color: PieceColor;
  on_board: boolean;
  x_cm: number;
  y_cm: number;
}

export interface ShotFrameView {
  time_s: number;
  bodies: [boolean, number, number][];
}

export interface RoomSnapshotView {
  schema_version: number;
  room_id: string;
  seq: number;
  mode: GameMode;
  rules_label: string;
  is_competition_official: boolean;
  surface_label: string;
  board_number: number;
  turn_index: number;
  active_seat: Seat;
  active_team: Team;
  doubles_enabled: boolean;
  scores: [number, number];
  pending_dues: [number, number];
  queen_state: unknown;
  phase: unknown;
  board_end_summary: [Team, number, string] | null;
  legal_intervals_cm: [number, number][];
  pieces: PieceView[];
  last_frames: ShotFrameView[];
  last_audit_events: unknown[];
  state_hash: string;
  ply_count: number;
}

export interface CreateRoomResp {
  room_id: string;
  seat_tokens: [Seat, string][];
  snapshot: RoomSnapshotView;
}

export interface SubmitShotResp {
  accepted: boolean;
  deduplicated: boolean;
  snapshot: RoomSnapshotView;
}

export interface BotSuggestResp {
  seat: Seat;
  baseline_s_cm: number;
  aim_angle_rad: number;
  power_speed_cm_s: number;
  family: string;
  expected_utility: number | null;
  pocketing_probability: number | null;
  foul_probability: number | null;
  pre_state_hash: string;
}

export interface PuzzleItem {
  id: string;
  title: string;
  category: string;
  difficulty: string;
  description: string;
}

export interface CreateRoomReq {
  schema_version: number;
  mode: GameMode;
  rules_profile: RulesProfileKind;
  doubles: boolean;
  surface_profile: string;
  bot_difficulty: BotDifficulty | null;
  bot_strategy: string | null;
  puzzle_id: string | null;
  enable_aim_noise: boolean;
  seed: number | null;
}

export interface SubmitShotReq {
  schema_version: number;
  player_token: string;
  seq: number;
  seat: Seat;
  baseline_s_cm: number;
  aim_angle_rad: number;
  power_speed_cm_s: number;
  claim_queen: boolean;
}
