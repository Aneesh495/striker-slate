use serde::{Deserialize, Serialize};
use ss_math::Fixed;

use crate::board::Seat;
use crate::error::RulesError;
use crate::events::ShotIntent;
use crate::replay::{MatchReplayV1, ReplayTurnV1};
use crate::spec::{GameMode, RulesProfileKind, RULES_SCHEMA_VERSION};

/// Portable Carrom Shot Notation (CSN-v1) textual header and move stream,
/// supporting human-readable game inspection and variation exchange.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CsnDocument {
    pub event: String,
    pub mode: GameMode,
    pub profile_kind: RulesProfileKind,
    pub doubles: bool,
    pub moves: Vec<CsnMove>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CsnMove {
    pub ply: usize,
    pub seat: Seat,
    pub s_cm: i64,
    pub angle_mdeg: i64,
    pub speed_mm_s: i64,
    pub claim_queen: bool,
    pub annotation: String,
}

impl CsnDocument {
    pub fn from_replay(event: &str, replay: &MatchReplayV1) -> Self {
        let moves = replay
            .turns
            .iter()
            .map(CsnMove::from_replay_turn)
            .collect();
        Self {
            event: event.to_string(),
            mode: replay.mode,
            profile_kind: replay.profile.kind,
            doubles: replay.profile.doubles_enabled,
            moves,
        }
    }

    pub fn format_text(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!("[Event \"{}\"]\n", self.event));
        out.push_str(&format!("[Mode \"{}\"]\n", self.mode.as_str()));
        out.push_str(&format!("[Profile \"{:?}\"]\n", self.profile_kind));
        out.push_str(&format!("[Doubles \"{}\"]\n\n", self.doubles));
        for m in &self.moves {
            let s_cm = (m.s_cm as f64) / 100.0;
            let deg = (m.angle_mdeg as f64) / 1000.0;
            let spd = (m.speed_mm_s as f64) / 10.0;
            let q = if m.claim_queen { "!Q" } else { "" };
            out.push_str(&format!(
                "{}. {}: s={:.2}cm a={:.3}deg v={:.1}cms{}{}\n",
                m.ply + 1,
                m.seat.label(),
                s_cm,
                deg,
                spd,
                q,
                if m.annotation.is_empty() {
                    String::new()
                } else {
                    format!(" {{{}}}", m.annotation)
                }
            ));
        }
        out
    }

    pub fn parse_text(input: &str) -> Result<Self, RulesError> {
        let mut event = "Striker Slate Match".to_string();
        let mut mode = GameMode::LocalHotSeat;
        let mut profile_kind = RulesProfileKind::IcfOfficial;
        let mut doubles = false;
        let mut moves = Vec::new();

        for raw in input.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if line.starts_with('[') && line.ends_with(']') {
                let inner = &line[1..line.len() - 1];
                if let Some((k, v)) = inner.split_once(' ') {
                    let val = v.trim().trim_matches('"');
                    match k {
                        "Event" => event = val.to_string(),
                        "Doubles" => doubles = val == "true",
                        "Mode" => {
                            mode = match val {
                                "pvp" => GameMode::PrivateOnlinePvp,
                                "pve" => GameMode::SoloPve,
                                "training" => GameMode::TrainingPuzzle,
                                "bot-vs-bot" => GameMode::BotVsBot,
                                _ => GameMode::LocalHotSeat,
                            };
                        }
                        "Profile" => {
                            if val.contains("CasualFreestyle") {
                                profile_kind = RulesProfileKind::CasualFreestyle;
                            } else if val.contains("CasualFast") {
                                profile_kind = RulesProfileKind::CasualFast;
                            }
                        }
                        _ => {}
                    }
                }
                continue;
            }
            moves.push(CsnMove::parse_line(line)?);
        }

        Ok(Self {
            event,
            mode,
            profile_kind,
            doubles,
            moves,
        })
    }
}

impl CsnMove {
    pub fn from_replay_turn(turn: &ReplayTurnV1) -> Self {
        let pocketed = turn.outcome.pocketed_pieces.len();
        let fault = turn.outcome.striker_pocketed.is_some();
        let annotation = match (pocketed, fault) {
            (0, false) => "miss".to_string(),
            (n, false) => format!("pocketed:{n}"),
            (n, true) => format!("pocketed:{n},striker_due"),
        };
        Self {
            ply: turn.ply,
            seat: turn.intent.seat,
            s_cm: (turn.intent.baseline_s_cm.to_f64() * 100.0).round() as i64,
            angle_mdeg: (turn.intent.aim_angle_rad.to_f64().to_degrees() * 1000.0).round() as i64,
            speed_mm_s: (turn.intent.power_speed_cm_s.to_f64() * 10.0).round() as i64,
            claim_queen: turn.intent.claim_queen,
            annotation,
        }
    }

    pub fn to_shot_intent(&self) -> ShotIntent {
        ShotIntent {
            schema_version: RULES_SCHEMA_VERSION,
            seat: self.seat,
            baseline_s_cm: Fixed::from_f64((self.s_cm as f64) / 100.0),
            aim_angle_rad: Fixed::wrap_angle(Fixed::from_f64(
                ((self.angle_mdeg as f64) / 1000.0).to_radians(),
            )),
            power_speed_cm_s: Fixed::from_f64((self.speed_mm_s as f64) / 10.0),
            claim_queen: self.claim_queen,
        }
    }

    pub fn parse_line(line: &str) -> Result<Self, RulesError> {
        let (main_part, annotation) = if let Some((l, r)) = line.split_once('{') {
            (l.trim(), r.trim_end_matches('}').trim().to_string())
        } else {
            (line, String::new())
        };
        let (ply_str, rest) = main_part.split_once('.').ok_or_else(|| RulesError::InvalidBoardState {
            reason: format!("malformed CSN move line: {line}"),
        })?;
        let ply = ply_str
            .trim()
            .parse::<usize>()
            .map_err(|_| RulesError::InvalidBoardState {
                reason: format!("invalid ply index `{ply_str}`"),
            })?
            .saturating_sub(1);

        let (seat_str, coords_str) = rest.split_once(':').ok_or_else(|| RulesError::InvalidBoardState {
            reason: format!("missing seat delimiter in `{line}`"),
        })?;
        let seat = match seat_str.trim() {
            "South" => Seat::South,
            "East" => Seat::East,
            "North" => Seat::North,
            "West" => Seat::West,
            other => {
                return Err(RulesError::InvalidBoardState {
                    reason: format!("unknown seat `{other}`"),
                })
            }
        };

        let mut s_cm = 0_i64;
        let mut angle_mdeg = 90_000_i64;
        let mut speed_mm_s = 2000_i64;
        let mut claim_queen = false;

        for tok in coords_str.split_whitespace() {
            let clean = tok.trim_end_matches("!Q");
            if tok.ends_with("!Q") {
                claim_queen = true;
            }
            if let Some(v) = clean.strip_prefix("s=").and_then(|x| x.strip_suffix("cm")) {
                let parsed: f64 = v.parse().map_err(|_| RulesError::InvalidBoardState {
                    reason: format!("invalid s token `{tok}`"),
                })?;
                s_cm = (parsed * 100.0).round() as i64;
            } else if let Some(v) = clean.strip_prefix("a=").and_then(|x| x.strip_suffix("deg")) {
                let parsed: f64 = v.parse().map_err(|_| RulesError::InvalidBoardState {
                    reason: format!("invalid angle token `{tok}`"),
                })?;
                angle_mdeg = (parsed * 1000.0).round() as i64;
            } else if let Some(v) = clean.strip_prefix("v=").and_then(|x| x.strip_suffix("cms")) {
                let parsed: f64 = v.parse().map_err(|_| RulesError::InvalidBoardState {
                    reason: format!("invalid speed token `{tok}`"),
                })?;
                speed_mm_s = (parsed * 10.0).round() as i64;
            }
        }

        Ok(Self {
            ply,
            seat,
            s_cm,
            angle_mdeg,
            speed_mm_s,
            claim_queen,
            annotation,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csn_round_trip_preserves_moves() {
        let doc = CsnDocument {
            event: "ICF Club Qualifier".to_string(),
            mode: GameMode::LocalHotSeat,
            profile_kind: RulesProfileKind::IcfOfficial,
            doubles: false,
            moves: vec![CsnMove {
                ply: 0,
                seat: Seat::South,
                s_cm: 1250,
                angle_mdeg: 84250,
                speed_mm_s: 2450,
                claim_queen: false,
                annotation: "pocketed:1".to_string(),
            }],
        };
        let txt = doc.format_text();
        let parsed = CsnDocument::parse_text(&txt).unwrap();
        assert_eq!(parsed.moves, doc.moves);
    }
}
