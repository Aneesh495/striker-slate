export interface RoomAnalysisPayload {
  room_id: string;
  patterns: {
    own_hangers: { piece_id: number; pocket_index: number; distance_cm: number }[];
    opp_hangers: { piece_id: number; pocket_index: number; distance_cm: number }[];
    clusters: { center_cm: [number, number]; own_count: number; opp_count: number }[];
    blocked_own_pieces: number[];
  };
  csn_text: string;
}

export async function fetchRoomAnalysis(roomId: string): Promise<RoomAnalysisPayload> {
  const res = await fetch(`/api/rooms/${encodeURIComponent(roomId)}/analysis`);
  const data = await res.json();
  if (!res.ok) throw new Error(data.error ?? `HTTP ${res.status}`);
  return data as RoomAnalysisPayload;
}
