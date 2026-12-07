use rts_base::{PlayerView, Rules, Sim, ViewFrame, ViewIntro};
use serde::{Deserialize, Serialize};

use crate::{
    MAX_MAP_NAME_CHARS, MatchSetup, NetError, Turn, check_size, decode, encode, validate_map_name,
};

pub const MAX_REPLAY_BYTES: usize = 32 * 1024 * 1024;
pub const MAX_REPLAY_TURNS: usize = 1_000_000;

/// Version of full replays: the setup and every player's turns. Version 10 introduced
/// multi-tile buildings; recordings from earlier versions are refused.
pub const REPLAY_VERSION: u32 = 10;
/// Version of player-perspective replays: one player's view frames.
pub const VIEW_REPLAY_VERSION: u32 = 10;

fn validate_version(version: u32, current: u32) -> Result<(), NetError> {
    match version.cmp(&current) {
        std::cmp::Ordering::Less => Err(NetError::OutdatedRecording),
        std::cmp::Ordering::Equal => Ok(()),
        std::cmp::Ordering::Greater => Err(NetError::invalid(
            "the recording was made by a newer version of the game",
        )),
    }
}

/// Only the version of a recording, read before the rest so that recordings in an older
/// layout still report their age instead of a parse error.
#[derive(Deserialize)]
struct Header {
    version: u32,
}

fn check_header(text: &str, current: u32) -> Result<(), NetError> {
    let header: Header = decode(text, MAX_REPLAY_BYTES)?;
    validate_version(header.version, current)
}

/// A full recording of a local match: the setup and every player's turns. Saved games and solo
/// replays use it; playback verifies the final state hash.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Replay {
    pub version: u32,
    pub setup: MatchSetup,
    pub turns: Vec<Turn>,
    pub final_hash: u64,
}

impl Replay {
    /// Starts a recording with the hash of the validated initial simulation.
    ///
    /// # Errors
    /// Returns an error if the match setup is invalid.
    pub fn new(setup: MatchSetup) -> Result<Self, NetError> {
        Self::with_version(setup, REPLAY_VERSION)
    }

    /// Starts a fresh recording with this setup and its original simulation rules.
    ///
    /// # Errors
    /// Returns an error if the recording version or match setup is invalid.
    pub fn restarted(&self) -> Result<Self, NetError> {
        Self::with_version(self.setup.clone(), self.version)
    }

    fn with_version(setup: MatchSetup, version: u32) -> Result<Self, NetError> {
        validate_version(version, REPLAY_VERSION)?;
        let final_hash = match_simulation(&setup)?.state_hash();
        Ok(Self {
            version,
            setup,
            turns: Vec::new(),
            final_hash,
        })
    }

    /// The initial simulation.
    ///
    /// # Errors
    /// Returns an error for an invalid version or setup.
    pub fn simulation(&self) -> Result<Sim, NetError> {
        validate_version(self.version, REPLAY_VERSION)?;
        match_simulation(&self.setup)
    }

    /// Records one applied turn and its resulting hash.
    ///
    /// # Errors
    /// Returns an error for unsupported versions, excessive turns or a nonsequential turn.
    pub fn push(&mut self, turn: Turn, hash: u64) -> Result<(), NetError> {
        validate_version(self.version, REPLAY_VERSION)?;
        if self.turns.len() >= MAX_REPLAY_TURNS {
            return Err(NetError::invalid("too many replay turns"));
        }
        let tick = u32::try_from(self.turns.len() + 1)
            .map_err(|_| NetError::invalid("replay tick overflow"))?;
        turn.validate(tick, self.setup.players)?;
        self.turns.push(turn);
        self.final_hash = hash;
        Ok(())
    }

    /// # Errors
    /// Returns an error for invalid recordings, final hash mismatches or excessive output.
    pub fn to_ron(&self) -> Result<String, NetError> {
        self.playback()?;
        encode(self, MAX_REPLAY_BYTES)
    }

    /// # Errors
    /// Returns an error for malformed, excessive or invalid recordings, including corruption.
    pub fn from_ron(text: &str) -> Result<Self, NetError> {
        Self::from_ron_with_sim(text).map(|(replay, _)| replay)
    }

    /// Like [`Self::from_ron`], and also returns the verified final simulation, so callers that
    /// continue the match do not play it back twice.
    ///
    /// # Errors
    /// Returns an error for malformed, excessive or invalid recordings, including corruption.
    pub fn from_ron_with_sim(text: &str) -> Result<(Self, Sim), NetError> {
        check_header(text, REPLAY_VERSION)?;
        let replay: Self = decode(text, MAX_REPLAY_BYTES)?;
        let sim = replay.playback()?;
        Ok((replay, sim))
    }

    /// Reconstructs the match and verifies the final state against the recorded hash.
    ///
    /// # Errors
    /// Returns an error for invalid setup, version, turns or a final hash mismatch.
    pub fn playback(&self) -> Result<Sim, NetError> {
        if self.turns.len() > MAX_REPLAY_TURNS {
            return Err(NetError::invalid("too many replay turns"));
        }
        let mut sim = self.simulation()?;
        for turn in &self.turns {
            turn.apply(&mut sim)?;
        }
        let actual = sim.state_hash();
        if actual != self.final_hash {
            return Err(NetError::HashMismatch {
                expected: self.final_hash,
                actual,
            });
        }
        Ok(sim)
    }
}

/// Builds the match of a full replay: units fight only what they see.
fn match_simulation(setup: &MatchSetup) -> Result<Sim, NetError> {
    let mut sim = setup.simulation()?;
    sim.enforce_fog();
    Ok(sim)
}

/// One player's recording of a match: the frames that player received. Online matches record
/// this because clients never receive the full setup or other players' commands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ViewReplay {
    pub version: u32,
    /// Display name of the map.
    pub map: String,
    pub rules: String,
    pub intro: ViewIntro,
    pub frames: Vec<ViewFrame>,
}

impl ViewReplay {
    /// Starts an empty recording.
    ///
    /// # Errors
    /// Returns an error for invalid rules or an inconsistent intro.
    pub fn new(map: String, rules: String, intro: ViewIntro) -> Result<Self, NetError> {
        let replay = Self {
            version: VIEW_REPLAY_VERSION,
            map,
            rules,
            intro,
            frames: Vec::new(),
        };
        replay.view()?;
        Ok(replay)
    }

    /// An empty view ready for the first frame.
    ///
    /// # Errors
    /// Returns an error for an unsupported version, invalid rules, or an inconsistent intro.
    pub fn view(&self) -> Result<PlayerView, NetError> {
        validate_version(self.version, VIEW_REPLAY_VERSION)?;
        validate_map_name(&self.map)?;
        check_size(self.map.len(), MAX_MAP_NAME_CHARS * 4)?;
        check_size(self.rules.len(), crate::MAX_SETUP_BYTES)?;
        Ok(PlayerView::new(Rules::from_ron(&self.rules)?, self.intro)?)
    }

    /// Records the next frame.
    ///
    /// # Errors
    /// Returns an error when the recording is full.
    pub fn push(&mut self, frame: ViewFrame) -> Result<(), NetError> {
        if self.frames.len() >= MAX_REPLAY_TURNS {
            return Err(NetError::invalid("too many replay frames"));
        }
        self.frames.push(frame);
        Ok(())
    }

    /// Ticks after the first frame.
    #[must_use]
    pub fn ticks(&self) -> u32 {
        u32::try_from(self.frames.len().saturating_sub(1)).unwrap_or(u32::MAX)
    }

    /// Applies every frame, checking that each one is valid and in sequence.
    ///
    /// # Errors
    /// Returns an error for an invalid header or frame.
    pub fn playback(&self) -> Result<PlayerView, NetError> {
        if self.frames.len() > MAX_REPLAY_TURNS {
            return Err(NetError::invalid("too many replay frames"));
        }
        let mut view = self.view()?;
        for frame in &self.frames {
            view.apply(frame.clone())?;
        }
        Ok(view)
    }
}

/// Either kind of recorded match.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Recording {
    Match(Replay),
    View(ViewReplay),
}

impl Recording {
    /// Decodes and verifies either kind of recording. A full replay also returns its final
    /// simulation.
    ///
    /// # Errors
    /// Returns an error for malformed, excessive, or invalid recordings.
    pub fn from_ron(text: &str) -> Result<(Self, Option<Sim>), NetError> {
        check_header(text, REPLAY_VERSION.max(VIEW_REPLAY_VERSION))?;
        if let Ok(replay) = decode::<ViewReplay>(text, MAX_REPLAY_BYTES) {
            replay.playback()?;
            return Ok((Self::View(replay), None));
        }
        let (replay, sim) = Replay::from_ron_with_sim(text)?;
        Ok((Self::Match(replay), Some(sim)))
    }

    /// # Errors
    /// Returns an error for invalid recordings or excessive output.
    pub fn to_ron(&self) -> Result<String, NetError> {
        match self {
            Self::Match(replay) => replay.to_ron(),
            Self::View(replay) => {
                replay.playback()?;
                encode(replay, MAX_REPLAY_BYTES)
            }
        }
    }

    /// Recorded ticks.
    #[must_use]
    pub fn ticks(&self) -> u32 {
        match self {
            Self::Match(replay) => u32::try_from(replay.turns.len()).unwrap_or(u32::MAX),
            Self::View(replay) => replay.ticks(),
        }
    }

    #[must_use]
    pub const fn players(&self) -> u8 {
        match self {
            Self::Match(replay) => replay.setup.players,
            Self::View(replay) => replay.intro.players,
        }
    }
}
