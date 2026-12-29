//! Local-only doubles arena: keep simulation, placement and adjudication in the native libraries.
use serde::Deserialize;
use serde_json::{json, Value};
use ss_math::{Fixed, NoiseSample};
use ss_physics::{pocket_centers, simulate_shot, PhysicsConfig, SurfaceProfile};
use ss_rules::{baseline_world_pos, legal_baseline_intervals, validate_striker_placement,
    BoardSpec, GameMode, MatchPhase, MatchState, RulesProfile, ShotIntent, RULES_SCHEMA_VERSION};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

#[derive(Deserialize)]
struct Stroke { position: f64, angle: f64, speed: f64, surface: String, claim_queen: bool }

#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
pub struct Arena { state: MatchState }

fn initial() -> MatchState {
    MatchState::new(GameMode::LocalHotSeat, BoardSpec::icf_standard(), RulesProfile::icf_official(true)).expect("validated standard doubles")
}
fn snapshot(s: &MatchState) -> Value {
    let spec = &s.spec;
    let pieces: Vec<_> = s.board.pieces.iter().map(|p| json!({
        "id": p.id, "color":p.color, "x":p.pos.x.to_f64(), "y":p.pos.y.to_f64(), "active":p.on_board
    })).collect();
    let intervals: Vec<_> = legal_baseline_intervals(&s.board,spec,&s.profile,s.active_seat).iter()
        .map(|r| [r.start_cm.to_f64(),r.end_cm.to_f64()]).collect();
    let pockets: Vec<_> = pocket_centers(spec).iter().map(|p| [p.x.to_f64(),p.y.to_f64()]).collect();
    json!({"pieces":pieces,"pockets":pockets,"half":spec.half_board_cm.to_f64(),
      "coinRadius":spec.coin_radius_cm.to_f64(),"strikerRadius":spec.striker_radius_cm.to_f64(),
      "pocketRadius":spec.pocket_radius_cm.to_f64(),"baselineHalf":spec.baseline_half_len_cm.to_f64(),
      "baselineOffset":spec.baseline_center_offset_cm.to_f64(),"centerRadius":spec.center_circle_radius_cm.to_f64(),
      "intervals":intervals,"seat":s.active_seat.label(),"team":s.active_team(),
      "phase":s.phase,"scores":s.scores,"queen":s.queen,"dues":s.dues,
      "board":s.board_number,"turn":s.turn_index,"hash":s.canonical_hash(),
      "boardComplete":matches!(s.phase,MatchPhase::BoardComplete{..}),
      "matchComplete":matches!(s.phase,MatchPhase::MatchComplete{..})})
}
fn result(v: Result<Value,String>) -> String { match v {
    Ok(value)=>json!({"value":value}).to_string(),
    Err(error)=>json!({"error":error}).to_string(),
}}
impl Arena {
    fn execute(&mut self, command: &str, payload: &str) -> Result<Value,String> {
        if payload.len()>4096 {return Err("Input too large".into());}
        match command {
            "state"=>Ok(snapshot(&self.state)),
            "reset"=>{ self.state=initial(); Ok(snapshot(&self.state)) },
            "next"=>{self.state.advance_to_next_board().map_err(|e|e.to_string())?;Ok(snapshot(&self.state))},
            "preview"|"shoot"=>{
                let input:Stroke=serde_json::from_str(payload).map_err(|e|e.to_string())?;
                if !input.position.is_finite() || !input.angle.is_finite() || !input.speed.is_finite() ||
                  input.angle.abs()>85.0 || input.position.abs()>self.state.spec.baseline_half_len_cm.to_f64() ||
                  !(18.0..=420.0).contains(&input.speed) {return Err("Stroke outside allowed controls".into());}
                let seat=self.state.active_seat;
                let pos=Fixed::from_f64(input.position);
                let angle=Fixed::wrap_angle(seat.inward_angle_rad()+Fixed::from_f64(input.angle.to_radians()));
                let place=validate_striker_placement(&self.state.board,&self.state.spec,&self.state.profile,seat,pos).map_err(|e|e.to_string())?;
                let p=baseline_world_pos(&self.state.spec,seat,pos);
                if command=="preview" {return Ok(json!({"legal":place.legal,"reason":place.reason,"x":p.x.to_f64(),"y":p.y.to_f64(),"angle":angle.to_f64()}));}
                if !place.legal {return Err(place.reason.unwrap_or("Illegal placement".into()));}
                let surface=match input.surface.as_str(){
                    "tournament"=>SurfaceProfile::tournament_powdered(),
                    "club"=>SurfaceProfile::club_standard(),
                    "dry"=>SurfaceProfile::worn_dry(),
                    _=>return Err("Unknown surface".into())
                };
                let intent=ShotIntent{schema_version:RULES_SCHEMA_VERSION,seat,baseline_s_cm:pos,aim_angle_rad:angle,
                    power_speed_cm_s:Fixed::from_f64(input.speed),claim_queen:input.claim_queen};
                let config=PhysicsConfig{surface,record_trajectory_frames:true,..PhysicsConfig::default()};
                let trace=simulate_shot(&self.state,&intent,&config,NoiseSample::zero()).map_err(|e|e.to_string())?;
                let mut updated=self.state.clone();
                let resolution=updated.apply_shot_outcome(&intent,&trace.outcome).map_err(|e|e.to_string())?;
                let count=trace.frames.len();
                let indices:Vec<_>=if count<=180 {(0..count).collect()} else {(0..180).map(|i|i*(count-1)/179).collect()};
                let frames:Vec<_>=indices.iter().map(|&i|&trace.frames[i]).collect();
                let receipt=json!({"intent":intent,"outcome":trace.outcome,"resolution":resolution,
                    "stats":trace.stats,"energy":trace.energy,"surface":input.surface,"traceHash":trace.outcome.trace_hash,
                    "nativeFrameCount":count,"frames":frames,"state":snapshot(&updated)});
                self.state=updated;
                Ok(receipt)
            }
            _=>Err("Unknown arena command".into())
        }
    }
}
#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
impl Arena {
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen(constructor))]
    pub fn new() -> Self { Self{state:initial()} }
    pub fn dispatch(&mut self,command:&str,payload:&str)->String { result(self.execute(command,payload)) }
}
#[cfg(test)]
mod tests {
    use super::*;
    const BREAK:&str=r#"{"position":0,"angle":0,"speed":320,"surface":"tournament","claim_queen":false}"#;
    #[test] fn actual_deterministic_break_and_rejection() {
        let mut a=Arena::new();let mut b=Arena::new();
        let x=a.execute("shoot",BREAK).unwrap();let y=b.execute("shoot",BREAK).unwrap();
        assert_eq!(x["traceHash"],y["traceHash"]);assert_eq!(x["state"]["hash"],y["state"]["hash"]);
        assert_eq!(x["state"]["turn"],1);assert!(x["frames"].as_array().unwrap().len()>1);
        let prior=a.state.canonical_hash();
        assert!(a.execute("shoot",&BREAK.replace("320","999")).is_err());
        assert_eq!(a.state.canonical_hash(),prior);
    }
}
