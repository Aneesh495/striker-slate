use serde::{Deserialize, Serialize};
use ss_math::sha256_hex;

use crate::foul_ledger::MatchFoulLedger;
use crate::match_history::{summarize_replay_analytics, MatchAnalyticsSummary};
use crate::notation::CsnDocument;
use crate::replay::MatchReplayV1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TournamentArchiveBook {
    pub schema_version: u32,
    pub event_title: String,
    pub white_player: String,
    pub black_player: String,
    pub rules_label: String,
    pub doubles_enabled: bool,
    pub analytics: MatchAnalyticsSummary,
    pub foul_ledger: MatchFoulLedger,
    pub csn_notation: String,
    pub book_sha256: String,
}

/// Compiles a verified `MatchReplayV1` into an archival self-describing book containing
/// CSN notation, board scorecards, foul ledger, and content SHA-256 checksum.
pub fn build_tournament_archive_book(
    event_title: &str,
    white_player: &str,
    black_player: &str,
    replay: &MatchReplayV1,
) -> Result<TournamentArchiveBook, String> {
    replay.verify_chain().map_err(|e| e.to_string())?;
    let analytics = summarize_replay_analytics(replay);
    let foul_ledger = MatchFoulLedger::from_replay(replay);
    let csn_notation = CsnDocument::from_replay(event_title, replay).format_text();

    let digest_src = format!(
        "{}|{}|{}|{}|{}",
        event_title, white_player, black_player, replay.final_state_hash, csn_notation
    );
    let book_sha256 = sha256_hex(digest_src.as_bytes());

    Ok(TournamentArchiveBook {
        schema_version: 1,
        event_title: event_title.to_string(),
        white_player: white_player.to_string(),
        black_player: black_player.to_string(),
        rules_label: replay.profile.label.clone(),
        doubles_enabled: replay.profile.doubles_enabled,
        analytics,
        foul_ledger,
        csn_notation,
        book_sha256,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fsm::MatchState;
    use crate::spec::{BoardSpec, GameMode, RulesProfile};

    #[test]
    fn archive_book_compiles_valid_replay_with_checksum() {
        let spec = BoardSpec::icf_standard();
        let st = MatchState::new(
            GameMode::LocalHotSeat,
            spec,
            RulesProfile::icf_official(false),
        )
        .unwrap();
        let rep = MatchReplayV1::from_initial_state(&st, vec![]);
        let book = build_tournament_archive_book("City Open", "Alice", "Bob", &rep).unwrap();
        assert_eq!(book.book_sha256.len(), 64);
        assert!(book.csn_notation.contains("City Open"));
    }
}
