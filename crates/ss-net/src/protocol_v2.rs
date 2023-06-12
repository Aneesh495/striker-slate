use serde::{Deserialize, Serialize};
use ss_math::Vec2Fx;
use ss_rules::{
    BoardSpec, BoardState, GameMode, MatchState, PieceColor, PieceId, PieceState, QueenState,
    RulesProfile, Seat,
};
use ss_search::{analyze_tactical_patterns, TacticalPatternSummary};

use crate::protocol::{CreateRoomResp, NetError, PieceView, NET_PROTOCOL_VERSION};
use crate::room::RoomManager;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomBoardReq {
    pub schema_version: u32,
    pub active_seat: Seat,
    pub queen_state: QueenState,
    pub surface_profile: String,
    pub pieces: Vec<PieceView>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoomAnalysisResp {
    pub room_id: String,
    pub patterns: TacticalPatternSummary,
    pub csn_text: String,
}

/// Validates a custom board setup submitted from the interactive Web UI puzzle editor
/// and registers an authoritative training room.
pub fn create_custom_board_room(
    mgr: &RoomManager,
    req: CustomBoardReq,
) -> Result<CreateRoomResp, NetError> {
    if req.schema_version != NET_PROTOCOL_VERSION {
        return Err(NetError::UnsupportedVersion {
            expected: NET_PROTOCOL_VERSION,
            found: req.schema_version,
        });
    }
    let spec = BoardSpec::icf_standard();
    let mut board = BoardState::empty_off_board();
    for pv in &req.pieces {
        if (pv.id as usize) >= PieceId::TOTAL_PIECES {
            return Err(NetError::InvalidRequest {
                field: "pieces",
                reason: format!("piece id {} out of range 0..19", pv.id),
            });
        }
        let pid = PieceId(pv.id);
        board.pieces[pv.id as usize] = PieceState {
            id: pid,
            color: pid.color(),
            pos: Vec2Fx::from_f64(pv.x_cm, pv.y_cm),
            on_board: pv.on_board,
            pocketed_by: if pv.on_board {
                None
            } else {
                Some(if pid.color() == PieceColor::White {
                    Seat::South
                } else {
                    Seat::North
                })
            },
        };
    }
    board.validate(&spec)?;
    let _state = MatchState::from_custom_board(
        GameMode::TrainingPuzzle,
        spec,
        RulesProfile::training_puzzle(),
        board,
        req.active_seat,
        req.queen_state,
    )?;

    // Delegate creation using training mode and update custom board cleanly
    mgr.create_custom_room_from_req(req)
}

pub fn compute_room_patterns(state: &MatchState, room_id: &str, csn_text: String) -> RoomAnalysisResp {
    let patterns = analyze_tactical_patterns(state, state.active_team());
    RoomAnalysisResp {
        room_id: room_id.to_string(),
        patterns,
        csn_text,
    }
}
