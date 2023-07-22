use serde::{Deserialize, Serialize};

/// Tracks rolling validation win-rates across curriculum stages and dynamically
/// manages stage progression and hard-layout replay ratios.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdaptiveCurriculumScheduler {
    pub current_stage: u8,
    pub promotion_threshold_acc: f32,
    pub hard_layout_ids: Vec<String>,
    pub stage_history: Vec<(usize, u8, f32)>,
}

impl AdaptiveCurriculumScheduler {
    pub fn new(promotion_threshold_acc: f32) -> Self {
        Self {
            current_stage: 1,
            promotion_threshold_acc,
            hard_layout_ids: Vec::new(),
            stage_history: Vec::new(),
        }
    }

    pub fn observe_epoch(&mut self, epoch: usize, val_acc: f32) -> u8 {
        self.stage_history.push((epoch, self.current_stage, val_acc));
        if val_acc >= self.promotion_threshold_acc && self.current_stage < 3 {
            self.current_stage += 1;
        }
        self.current_stage
    }

    pub fn record_hard_layout(&mut self, layout_id: String) {
        if !self.hard_layout_ids.contains(&layout_id) {
            if self.hard_layout_ids.len() >= 128 {
                self.hard_layout_ids.remove(0);
            }
            self.hard_layout_ids.push(layout_id);
        }
    }
}
