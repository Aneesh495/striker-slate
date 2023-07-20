use serde::{Deserialize, Serialize};
use ss_math::{ChaCha8Rng, NoiseSample};
use ss_physics::{simulate_shot, PhysicsConfig};
use ss_rules::{MatchPhase, MatchState, ShotIntent, Team};

use crate::bot::ShotNoiseProfile;
use crate::candidates::{generate_candidates, ShotCandidate};
use crate::utility::evaluate_board_utility;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MctsSearchStats {
    pub simulations_run: usize,
    pub root_children: usize,
    pub best_mean_value: f64,
    pub runner_up_value: f64,
}

struct MctsNode {
    state: MatchState,
    _perspective: Team,
    visits: usize,
    value_sum: f64,
    prior: f64,
    intent_from_parent: Option<ShotIntent>,
    children: Vec<MctsNode>,
    expanded: bool,
}

impl MctsNode {
    fn new(state: MatchState, _perspective: Team, prior: f64, intent: Option<ShotIntent>) -> Self {
        Self {
            state,
            _perspective,
            visits: 0,
            value_sum: 0.0,
            prior,
            intent_from_parent: intent,
            children: Vec::new(),
            expanded: false,
        }
    }

    fn puct_score(&self, parent_visits: usize, c_puct: f64) -> f64 {
        let q = if self.visits > 0 {
            self.value_sum / (self.visits as f64)
        } else {
            0.0
        };
        let u = c_puct * self.prior * ((parent_visits.max(1) as f64).sqrt() / (1.0 + self.visits as f64));
        q + u
    }
}

/// Progressive-widening PUCT Monte Carlo Tree Search over continuous Carrom shots.
pub fn run_progressive_mcts(
    root_state: &MatchState,
    physics_cfg: &PhysicsConfig,
    noise: &ShotNoiseProfile,
    simulations: usize,
    branch_cap: usize,
    seed: u64,
) -> Option<(ShotCandidate, MctsSearchStats)> {
    let root_cands = generate_candidates(root_state, branch_cap);
    if root_cands.is_empty() {
        return None;
    }
    let perspective = root_state.active_team();
    let base_u = evaluate_board_utility(root_state, perspective);
    let mut root = MctsNode::new(root_state.clone(), perspective, 1.0, None);
    root.expanded = true;

    for cand in &root_cands {
        if let Ok(tr) = simulate_shot(root_state, &cand.intent, physics_cfg, NoiseSample::zero()) {
            let mut nxt = root_state.clone();
            if nxt.apply_shot_outcome(&cand.intent, &tr.outcome).is_ok() {
                let prior = (0.5 + 0.35 * cand.heuristic_prior).clamp(0.05, 1.5);
                root.children
                    .push(MctsNode::new(nxt, perspective, prior, Some(cand.intent.clone())));
            }
        }
    }
    if root.children.is_empty() {
        return None;
    }

    let mut rng = ChaCha8Rng::from_seed(seed);
    let c_puct = 1.45_f64;

    for _sim in 0..simulations {
        // Select leaf via PUCT
        let child_idx = {
            let p_vis = root.visits;
            root.children
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.puct_score(p_vis, c_puct).total_cmp(&b.1.puct_score(p_vis, c_puct)))
                .map(|(i, _)| i)
                .unwrap_or(0)
        };

        let child = &mut root.children[child_idx];
        let leaf_val = if matches!(
            child.state.phase,
            MatchPhase::BoardComplete { .. } | MatchPhase::MatchComplete { .. }
        ) {
            ((evaluate_board_utility(&child.state, perspective) - base_u) / 25.0).tanh()
        } else {
            // Expand 2nd-ply noisy rollout from child
            let sub_cands = generate_candidates(&child.state, 6);
            if let Some(sc) = sub_cands.first() {
                let ns = NoiseSample::sample(
                    &mut rng,
                    noise.sigma_x_cm,
                    noise.sigma_angle_rad,
                    noise.sigma_power_frac,
                );
                if let Ok(tr) = simulate_shot(&child.state, &sc.intent, physics_cfg, ns) {
                    let mut nxt2 = child.state.clone();
                    if nxt2.apply_shot_outcome(&sc.intent, &tr.outcome).is_ok() {
                        ((evaluate_board_utility(&nxt2, perspective) - base_u) / 25.0).tanh()
                    } else {
                        ((evaluate_board_utility(&child.state, perspective) - base_u) / 25.0).tanh()
                    }
                } else {
                    ((evaluate_board_utility(&child.state, perspective) - base_u) / 25.0).tanh()
                }
            } else {
                ((evaluate_board_utility(&child.state, perspective) - base_u) / 25.0).tanh()
            }
        };

        child.visits += 1;
        child.value_sum += leaf_val;
        root.visits += 1;
        root.value_sum += leaf_val;
    }

    let mut ranked: Vec<(usize, f64)> = root
        .children
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let mv = if c.visits > 0 {
                c.value_sum / (c.visits as f64)
            } else {
                -99.0
            };
            (i, mv)
        })
        .collect();
    ranked.sort_by(|a, b| b.1.total_cmp(&a.1));

    let best_i = ranked[0].0;
    let best_intent = root.children[best_i].intent_from_parent.clone()?;
    let chosen_cand = root_cands
        .into_iter()
        .find(|c| c.intent == best_intent)
        .unwrap_or_else(|| {
            ShotCandidate {
                family: crate::candidates::CandidateFamily::Direct,
                target_piece: None,
                target_pocket: None,
                intent: best_intent,
                cut_angle_deg: 0.0,
                geometric_clearance: 1.0,
                bank_info: None,
                heuristic_prior: 0.5,
            }
        });

    let stats = MctsSearchStats {
        simulations_run: simulations,
        root_children: root.children.len(),
        best_mean_value: ranked[0].1,
        runner_up_value: ranked.get(1).map_or(ranked[0].1, |x| x.1),
    };
    Some((chosen_cand, stats))
}
