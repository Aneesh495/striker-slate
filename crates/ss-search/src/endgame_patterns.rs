use serde::{Deserialize, Serialize};
use ss_physics::pocket_centers;
use ss_rules::{MatchState, PieceColor, PieceId};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum EndgameMotifKind {
    CornerHanger,
    ReturnPocketThreat,
    DoubleClusteredPair,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EndgameMotif {
    pub kind: EndgameMotifKind,
    pub primary_piece: PieceId,
    pub secondary_piece: Option<PieceId>,
    pub pocket_index: Option<u8>,
    pub priority_weight: f64,
}

/// Scans `MatchState` for tactical late-game Carrom motifs (easy corner hangers,
/// high-risk baseline return shots, and tight adjacent opponent-blocking pairs).
pub fn detect_endgame_motifs(state: &MatchState) -> Vec<EndgameMotif> {
    let mut motifs = Vec::new();
    let own_color = state.active_team().piece_color();
    let pockets = pocket_centers(&state.spec);
    let active: Vec<_> = state.board.pieces.iter().filter(|p| p.on_board).collect();

    for &p in &active {
        let (px, py) = p.pos.to_f64_pair();
        for (p_idx, &pk) in pockets.iter().enumerate() {
            let (kx, ky) = pk.to_f64_pair();
            let d = (px - kx).hypot(py - ky);
            if d < 12.0 && (p.color == own_color || p.color == PieceColor::Queen) {
                let is_return = (p_idx == 2 || p_idx == 3) && py < -18.0;
                motifs.push(EndgameMotif {
                    kind: if is_return {
                        EndgameMotifKind::ReturnPocketThreat
                    } else {
                        EndgameMotifKind::CornerHanger
                    },
                    primary_piece: p.id,
                    secondary_piece: None,
                    pocket_index: Some(p_idx as u8),
                    priority_weight: (14.0 - d) * if p.color == PieceColor::Queen { 1.4 } else { 1.0 },
                });
            }
        }
    }

    for (i, &pa) in active.iter().enumerate() {
        for &pb in &active[(i + 1)..] {
            if pa.pos.dist(pb.pos).to_f64() < 3.6 && (pa.color == own_color || pb.color == own_color) {
                motifs.push(EndgameMotif {
                    kind: EndgameMotifKind::DoubleClusteredPair,
                    primary_piece: pa.id,
                    secondary_piece: Some(pb.id),
                    pocket_index: None,
                    priority_weight: 2.5,
                });
            }
        }
    }

    motifs.sort_by(|a, b| b.priority_weight.total_cmp(&a.priority_weight));
    motifs
}

#[cfg(test)]
mod tests {
    use super::*;
    use ss_math::Vec2Fx;
    use ss_rules::{BoardSpec, BoardState, GameMode, MatchPhase, RulesProfile, Seat};

    #[test]
    fn motif_detector_finds_corner_hangers_and_touching_pairs() {
        let spec = BoardSpec::icf_standard();
        let mut st = MatchState::new(
            GameMode::LocalHotSeat,
            spec,
            RulesProfile::icf_official(false),
        )
        .unwrap();
        st.board = BoardState::empty_off_board();
        st.phase = MatchPhase::NormalPlay;
        st.active_seat = Seat::South;
        st.board.pieces[0].on_board = true;
        st.board.pieces[0].color = PieceColor::White;
        st.board.pieces[0].pos = Vec2Fx::from_f64(28.0, 28.0);
        st.board.pieces[1].on_board = true;
        st.board.pieces[1].color = PieceColor::White;
        st.board.pieces[1].pos = Vec2Fx::from_f64(0.0, 0.0);
        st.board.pieces[9].on_board = true;
        st.board.pieces[9].color = PieceColor::Black;
        st.board.pieces[9].pos = Vec2Fx::from_f64(3.2, 0.0);

        let motifs = detect_endgame_motifs(&st);
        assert!(motifs.iter().any(|m| m.kind == EndgameMotifKind::CornerHanger));
        assert!(motifs.iter().any(|m| m.kind == EndgameMotifKind::DoubleClusteredPair));
    }
}
