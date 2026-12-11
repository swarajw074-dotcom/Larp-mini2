//! Which of a frame's two halves is the wall the frame rate stands at, said
//! once a second with the frame line.
//!
//! A frame takes what its work on the CPU takes (the title's threads
//! recording, and the layer preparing submissions for them) and what its
//! work on the card takes (the passes and dispatches it sent). The frame
//! line has both in milliseconds, and the card's own busy share of its
//! clock. Neither half says which one holds the other back, so the line
//! names the one that would still be there if the other were free:
//!
//! - the card's clock busy, and the CPU half of the frame a small part of
//!   the frame's time: the card;
//! - the CPU half most of the frame, and the card idle for a good part of
//!   it: the CPU (the title's threads and the layer's preparation);
//! - neither, and a frame much longer than either half: the card's own
//!   waits and the submission's bookkeeping, which is neither.
//!
//! Why it is worth a line: a card's pixels cut by two thirds bought a
//! third of the frame time back on one 4 GB laptop (`LOW_VRAM_PLAN` says
//! why), which no GPU-bound frame would do. A frame line that says which
//! half is the wall is the difference between tuning the picture and tuning
//! what is left.

/// A frame's halves: the time it took, the time the CPU spent on it, and
/// the card's busy share of that time (percent, NaN where it is not
/// counted).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Halves {
    /// The frame's time, milliseconds.
    pub frame_ms: f64,
    /// The CPU's part of it: the title's recording and the layer's
    /// preparation, milliseconds.
    pub cpu_ms: f64,
    /// The card's busy share of the frame's time, percent, NaN if unknown.
    pub card_busy: f64,
}

impl Halves {
    /// The share of the frame the card was idle and the CPU was working:
    /// the part the card could have taken had it been asked.
    fn cpu_held(&self) -> f64 {
        ((self.frame_ms - self.cpu_ms * self.card_busy / 100.0) / self.frame_ms).clamp(0.0, 1.0)
    }

    /// Which half is the wall, as [`Wall`].
    pub fn wall(&self) -> Wall {
        if !(self.frame_ms > 0.0) || !self.cpu_ms.is_finite() {
            return Wall::Unknown;
        }
        let cpu = (self.cpu_ms / self.frame_ms).clamp(0.0, 1.0);
        // What neither half accounts for: the card's waits, its driver's
        // time between the submissions, and the presents.
        let other = (1.0 - cpu - self.card_busy / 100.0).max(0.0);
        if !self.card_busy.is_finite() {
            // No clock count (the card's meter absent): the CPU's share
            // against the frame's is all there is.
            return if cpu >= 0.85 { Wall::Cpu } else { Wall::Unknown };
        }
        if self.card_busy >= 90.0 {
            Wall::Card
        } else if cpu >= 0.6 && self.card_busy <= 75.0 {
            Wall::Cpu
        } else if other >= 0.35 && self.card_busy <= 75.0 && cpu <= 0.5 {
            Wall::Waits
        } else if self.card_busy >= 60.0 && cpu >= 0.5 {
            Wall::Both
        } else {
            Wall::Unknown
        }
    }
}

/// The half a frame's time stands at ([`Halves::wall`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wall {
    /// The card is busy nearly all of a frame: a smaller picture, fewer
    /// passes on it, and a shorter queue for it.
    Card,
    /// The CPU half is most of the frame with the card idle for much of it:
    /// the title's threads and the layer's preparation.
    Cpu,
    /// Neither half is most of it: the card's waits, the submissions'
    /// bookkeeping, the presents.
    Waits,
    /// Both, near enough that taking one away would leave the other.
    Both,
    /// Not enough figures for the second.
    Unknown,
}

impl Wall {
    /// What the line says, and what to do about it.
    fn said(self) -> &'static str {
        match self {
            Wall::Card => {
                "the card is the wall: a smaller picture, the passes cut (`LOW_VRAM_PLAN`), or fewer of them a frame"
            }
            Wall::Cpu => {
                "the CPU is the wall: the title's own setting levels and densities cut, its recording threads given \
                 cores, and the layer's preparation (copies) cut"
            }
            Wall::Waits => {
                "neither half is the wall: the card's waits and the submissions' bookkeeping are"
            }
            Wall::Both => "both halves are the wall, near enough",
            Wall::Unknown => "which half is the wall is not told by these figures",
        }
    }
}

/// The CPU's part of a frame from the frame line's two CPU figures: what
/// the title's threads took (preparing the submissions, `cpu_ms`) and what
/// copying back into its memory took (`back_ms`), which the line counts
/// apart but this side of the frame has in the same time.
pub fn cpu_of(cpu_ms: f64, back_ms: f64) -> f64 {
    cpu_ms + back_ms
}

/// The frame line's addition: the halves as milliseconds, and which of them
/// the frame stands at (empty for the first second, which has no card
/// figure yet).
///
/// The same verdict is said a second time, a line of its own at `info`, once
/// every few seconds: the frame line's own line is at `debug` (the counters
/// it carries are not for a release log), so the one thing a player is asked
/// to read for a slow frame was not in the log they were asked to send.
/// Every third one at most, so a run of ten minutes keeps twenty lines and
/// not six hundred.
pub(crate) fn verdict(frame_ms: f64, cpu_ms: f64, back_ms: f64, card_busy: f64) -> String {
    static SAID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let halves = Halves {
        frame_ms,
        cpu_ms: cpu_of(cpu_ms, back_ms),
        card_busy,
    };
    if !card_busy.is_finite() {
        return String::new();
    }
    let wall = halves.wall();
    if SAID.fetch_add(1, std::sync::atomic::Ordering::Relaxed) % 3 == 0 {
        tracing::info!(
            frame_ms,
            cpu_ms = halves.cpu_ms,
            card_busy,
            held_by_the_cpu = halves.cpu_held() * 100.0,
            wall = wall.said(),
            "frame: which half of a frame the frame rate stands at"
        );
    }
    format!(
        "; the wall: {:.0}% of the frame with the card idle and the CPU working ({}): {}",
        halves.cpu_held() * 100.0,
        match wall {
            Wall::Card => "the card",
            Wall::Cpu => "the CPU",
            Wall::Waits => "neither half",
            Wall::Both => "both halves",
            Wall::Unknown => "not told",
        },
        wall.said()
    )
}

#[cfg(test)]
mod tests {
    use super::{Halves, Wall};

    fn wall(frame_ms: f64, cpu_ms: f64, card_busy: f64) -> Wall {
        Halves {
            frame_ms,
            cpu_ms,
            card_busy,
        }
        .wall()
    }

    #[test]
    fn a_busy_card_is_the_wall_however_the_cpu_is() {
        // A frame of 100 ms with the card busy the whole time.
        assert_eq!(wall(100.0, 20.0, 98.0), Wall::Card);
        assert_eq!(wall(100.0, 60.0, 95.0), Wall::Card);
    }

    #[test]
    fn a_cpu_that_works_most_of_the_frame_with_the_card_idle_is_the_wall() {
        // Half resolution, 100 ms a frame, 80 ms of it on the CPU, the card
        // busy a third of the time: the shape a cut-up picture leaves when
        // the frame rate did not follow it.
        assert_eq!(wall(100.0, 80.0, 33.0), Wall::Cpu);
        assert_eq!(wall(100.0, 65.0, 30.0), Wall::Cpu);
    }

    #[test]
    fn a_frame_neither_half_accounts_for_is_neither() {
        assert_eq!(wall(100.0, 20.0, 20.0), Wall::Waits);
    }

    #[test]
    fn a_frame_both_halves_hold_is_both() {
        assert_eq!(wall(100.0, 55.0, 65.0), Wall::Both);
    }

    #[test]
    fn the_cpu_is_the_preparation_and_the_copy_back_together() {
        assert_eq!(super::cpu_of(4.0, 1.5), 5.5);
        assert_eq!(super::cpu_of(0.0, 0.0), 0.0);
    }

    #[test]
    fn no_card_figure_says_nothing_unless_the_cpu_alone_holds_the_frame() {
        assert_eq!(wall(100.0, 95.0, f64::NAN), Wall::Cpu);
        assert_eq!(wall(100.0, 40.0, f64::NAN), Wall::Unknown);
        assert_eq!(wall(0.0, 40.0, 50.0), Wall::Unknown);
    }
}
