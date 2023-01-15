use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use ss_math::{sha256_hex, ChaCha8Rng, Vec2Fx};
use ss_rules::{
    standard_icf_rack, BoardSpec, BoardState, GameMode, MatchState, PieceColor, PieceId,
    PieceState, QueenState, RulesProfile, Seat, Team,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FrozenLayout {
    pub id: String,
    pub stage: u8,
    pub category: String,
    pub state: MatchState,
    pub layout_hash: String,
}

/// Disjoint train / validation / held-out test layout registry frozen before fitting.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SplitRegistryV1 {
    pub schema_version: u32,
    pub split_seed: u64,
    pub train_hash: String,
    pub val_hash: String,
    pub held_out_test_hash: String,
    pub train: Vec<FrozenLayout>,
    pub val: Vec<FrozenLayout>,
    pub held_out_test: Vec<FrozenLayout>,
}

impl SplitRegistryV1 {
    /// Verifies that train, val, and held-out test sets share zero board hashes.
    pub fn verify_disjoint(&self) -> bool {
        let tr: HashSet<&str> = self.train.iter().map(|l| l.layout_hash.as_str()).collect();
        let va: HashSet<&str> = self.val.iter().map(|l| l.layout_hash.as_str()).collect();
        let te: HashSet<&str> = self
            .held_out_test
            .iter()
            .map(|l| l.layout_hash.as_str())
            .collect();
        tr.is_disjoint(&va) && tr.is_disjoint(&te) && va.is_disjoint(&te)
    }
}

fn generate_random_layout(
    spec: &BoardSpec,
    rng: &mut ChaCha8Rng,
    stage: u8,
    idx: usize,
    split_tag: &str,
) -> FrozenLayout {
    let profile = RulesProfile::icf_official(false);
    let mut board = BoardState::empty_off_board();

    let (n_white, n_black, include_queen, category) = match stage {
        1 => (
            1 + ((rng.next_u64() % 3) as usize),
            ((rng.next_u64() % 2) as usize),
            false,
            "stage1-direct-bank",
        ),
        2 => (
            2 + ((rng.next_u64() % 4) as usize),
            2 + ((rng.next_u64() % 4) as usize),
            true,
            "stage2-queen-tactics",
        ),
        _ => {
            if idx % 5 == 0 {
                let rack = standard_icf_rack(spec, Seat::South);
                let state = MatchState::new(GameMode::BotVsBot, spec.clone(), profile).unwrap();
                let h = format!("{}-{}", rack.canonical_hash(), idx);
                return FrozenLayout {
                    id: format!("{split_tag}-{idx:04}"),
                    stage: 3,
                    category: "stage3-full-break".to_string(),
                    layout_hash: sha256_hex(h.as_bytes()),
                    state,
                };
            }
            (
                4 + ((rng.next_u64() % 5) as usize),
                4 + ((rng.next_u64() % 5) as usize),
                rng.next_f64() > 0.25,
                "stage3-midgame",
            )
        }
    };

    let min_sep = spec.coin_diameter_cm.to_f64() + 0.35;
    let mut placed: Vec<(f64, f64)> = Vec::new();
    let mut sample_pos = |r: &mut ChaCha8Rng| -> (f64, f64) {
        for _ in 0..80 {
            let x = (r.next_f64() - 0.5) * 62.0;
            let y = (r.next_f64() - 0.5) * 62.0;
            // Avoid sitting directly on South/North baselines
            if (y.abs() - spec.baseline_center_offset_cm.to_f64()).abs() < 4.2 {
                continue;
            }
            if placed
                .iter()
                .all(|&(px, py)| (px - x).hypot(py - y) >= min_sep)
            {
                placed.push((x, y));
                return (x, y);
            }
        }
        (0.0, 0.0)
    };

    for i in 0..n_white.min(9) {
        let (x, y) = sample_pos(rng);
        board.pieces[i] = PieceState {
            id: PieceId(i as u8),
            color: PieceColor::White,
            pos: Vec2Fx::from_f64(x, y),
            on_board: true,
            pocketed_by: None,
        };
    }
    for i in 0..n_black.min(9) {
        let (x, y) = sample_pos(rng);
        let id = 9 + i;
        board.pieces[id] = PieceState {
            id: PieceId(id as u8),
            color: PieceColor::Black,
            pos: Vec2Fx::from_f64(x, y),
            on_board: true,
            pocketed_by: None,
        };
    }
    if include_queen {
        let (x, y) = sample_pos(rng);
        board.pieces[18] = PieceState {
            id: PieceId::QUEEN,
            color: PieceColor::Queen,
            pos: Vec2Fx::from_f64(x, y),
            on_board: true,
            pocketed_by: None,
        };
    }
    for p in &mut board.pieces {
        if !p.on_board && p.color != PieceColor::Queen {
            p.pocketed_by = Some(if p.color == PieceColor::White {
                Seat::South
            } else {
                Seat::North
            });
        }
    }

    let queen_state = if include_queen {
        QueenState::OnBoard
    } else {
        QueenState::Covered {
            holder_team: Team::Black,
        }
    };
    let state = MatchState::from_custom_board(
        GameMode::BotVsBot,
        spec.clone(),
        profile,
        board,
        Seat::South,
        queen_state,
    )
    .unwrap();
    let hash = state.canonical_hash();
    FrozenLayout {
        id: format!("{split_tag}-{idx:04}"),
        stage,
        category: category.to_string(),
        state,
        layout_hash: hash,
    }
}

fn hash_split(layouts: &[FrozenLayout]) -> String {
    let mut joined = String::new();
    for l in layouts {
        joined.push_str(&l.layout_hash);
        joined.push('\n');
    }
    sha256_hex(joined.as_bytes())
}

/// Builds and freezes disjoint train/val/held-out-test splits from `split_seed`.
pub fn build_frozen_splits(
    spec: &BoardSpec,
    split_seed: u64,
    n_train: usize,
    n_val: usize,
    n_test: usize,
) -> SplitRegistryV1 {
    let mut rng = ChaCha8Rng::from_seed(split_seed);
    let mut seen: HashSet<String> = HashSet::new();

    let mut fill = |count: usize, tag: &str, force_eval_mix: bool| -> Vec<FrozenLayout> {
        let mut list = Vec::with_capacity(count);
        let mut idx = 0;
        while list.len() < count {
            let stage = if force_eval_mix {
                match idx % 4 {
                    0 => 1,
                    1 | 2 => 2,
                    _ => 3,
                }
            } else {
                match idx % 3 {
                    0 => 1,
                    1 => 2,
                    _ => 3,
                }
            };
            let cand = generate_random_layout(spec, &mut rng, stage, idx, tag);
            idx += 1;
            if seen.insert(cand.layout_hash.clone()) {
                list.push(cand);
            }
        }
        list
    };

    let train = fill(n_train, "train", false);
    let val = fill(n_val, "val", true);
    let held_out_test = fill(n_test, "test", true);

    SplitRegistryV1 {
        schema_version: 1,
        split_seed,
        train_hash: hash_split(&train),
        val_hash: hash_split(&val),
        held_out_test_hash: hash_split(&held_out_test),
        train,
        val,
        held_out_test,
    }
}
