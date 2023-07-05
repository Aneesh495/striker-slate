use serde::{Deserialize, Serialize};

use crate::spec::RulesProfile;

/// Structured reference linking Striker Slate rule enforcement to Indian Carrom
/// Federation (ICF) tournament law clauses and casual profile deviations.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IcfLawClause {
    pub clause_id: String,
    pub topic: String,
    pub official_rule: String,
    pub casual_alternative: String,
    pub enforced_by_profile: bool,
}

pub fn audit_icf_clauses(profile: &RulesProfile) -> Vec<IcfLawClause> {
    vec![
        IcfLawClause {
            clause_id: "ICF-L04".to_string(),
            topic: "Playing Surface & Corner Pockets".to_string(),
            official_rule: "Square surface 73.50-74.00 cm; 4 inward round corner pockets 4.45 cm diameter.".to_string(),
            casual_alternative: "Same tournament board geometry preserved.".to_string(),
            enforced_by_profile: true,
        },
        IcfLawClause {
            clause_id: "ICF-L19".to_string(),
            topic: "Baseline Moon-Cut Placement".to_string(),
            official_rule: "Striker must cover both baseline lines and either cleanly cover or clear the 3.18 cm end base circles.".to_string(),
            casual_alternative: "Partial overlap with end base circles tolerated.".to_string(),
            enforced_by_profile: !profile.forgive_partial_base_circle_overlap,
        },
        IcfLawClause {
            clause_id: "ICF-L40".to_string(),
            topic: "Break Attempts".to_string(),
            official_rule: "Up to 3 break attempts allowed if pack is untouched without striker fault.".to_string(),
            casual_alternative: "Single break turn without retry.".to_string(),
            enforced_by_profile: profile.break_attempts_limit == 3,
        },
        IcfLawClause {
            clause_id: "ICF-L61".to_string(),
            topic: "Queen Eligibility & Cover".to_string(),
            official_rule: "Queen requires at least 1 own coin pocketed first (or simultaneous cover) and must be covered in the same or immediate next stroke.".to_string(),
            casual_alternative: "Queen may be pocketed at any time prior to last coin.".to_string(),
            enforced_by_profile: profile.queen_requires_prior_own_coin,
        },
        IcfLawClause {
            clause_id: "ICF-L63".to_string(),
            topic: "Last Carromman With Uncovered Queen".to_string(),
            official_rule: "Pocketing last own carromman while Queen remains uncovered on board forfeits the board.".to_string(),
            casual_alternative: "No automatic board forfeiture if last coin is pocketed first.".to_string(),
            enforced_by_profile: profile.forfeit_board_if_last_coin_with_uncovered_queen,
        },
        IcfLawClause {
            clause_id: "ICF-L82".to_string(),
            topic: "Doubles Right-Hand Turn Order".to_string(),
            official_rule: "Partners sit opposite; turn passes sequentially to the player on the right-hand side.".to_string(),
            casual_alternative: "Singles alternates North-South.".to_string(),
            enforced_by_profile: profile.doubles_enabled,
        },
        IcfLawClause {
            clause_id: "ICF-L92".to_string(),
            topic: "22-Point Queen Bonus Cap".to_string(),
            official_rule: "Once a team reaches >= 22 points, Queen bonus becomes 0 points up to 29-point match win.".to_string(),
            casual_alternative: "Queen retains 3-point bonus throughout match.".to_string(),
            enforced_by_profile: profile.queen_score_cap == 22,
        },
    ]
}
