use crate::error::{VoiceError, VoiceErrorKind};
use crate::frame::ControlFrame;
use crate::ids::Epoch;
use crate::time::VoiceInstant;

/// Owns conversational output epochs for a single voice session.
///
/// Host/UI commands never assign epochs directly. The scheduler advances this
/// manager and then stamps internal control frames with the returned epoch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EpochManager {
    current: Epoch,
}

impl Default for EpochManager {
    fn default() -> Self {
        Self {
            current: Epoch::ZERO,
        }
    }
}

impl EpochManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_current(current: Epoch) -> Self {
        Self { current }
    }

    pub fn current(&self) -> Epoch {
        self.current
    }

    pub fn is_current(&self, epoch: Epoch) -> bool {
        self.current == epoch
    }

    pub fn interrupt(&mut self) -> Result<EpochTransition, VoiceError> {
        self.advance("epoch overflow while handling interrupt")
    }

    pub fn cancel_turn(&mut self) -> Result<EpochTransition, VoiceError> {
        self.advance("epoch overflow while cancelling turn")
    }

    pub fn flush_epoch(
        &self,
        epoch: Epoch,
        at: VoiceInstant,
        reason: impl Into<String>,
    ) -> ControlFrame {
        ControlFrame::Flush {
            epoch,
            at,
            reason: reason.into(),
        }
    }

    fn advance(&mut self, overflow_message: &'static str) -> Result<EpochTransition, VoiceError> {
        let previous = self.current;
        let current = previous
            .checked_next()
            .ok_or_else(|| VoiceError::new(VoiceErrorKind::Internal, overflow_message))?;
        self.current = current;
        Ok(EpochTransition { previous, current })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EpochTransition {
    pub previous: Epoch,
    pub current: Epoch,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn epoch_starts_at_zero() {
        let manager = EpochManager::new();

        assert_eq!(manager.current(), Epoch::ZERO);
        assert!(manager.is_current(Epoch::ZERO));
    }

    #[test]
    fn interrupt_increments_epoch() {
        let mut manager = EpochManager::new();

        let transition = manager.interrupt().expect("epoch should advance");

        assert_eq!(transition.previous, Epoch::ZERO);
        assert_eq!(transition.current, Epoch::new(1));
        assert_eq!(manager.current(), Epoch::new(1));
    }

    #[test]
    fn cancel_turn_increments_epoch() {
        let mut manager = EpochManager::with_current(Epoch::new(41));

        let transition = manager.cancel_turn().expect("epoch should advance");

        assert_eq!(transition.previous, Epoch::new(41));
        assert_eq!(transition.current, Epoch::new(42));
        assert!(manager.is_current(Epoch::new(42)));
    }

    #[test]
    fn flush_epoch_does_not_increment_epoch() {
        let manager = EpochManager::with_current(Epoch::new(9));

        let frame = manager.flush_epoch(Epoch::new(7), VoiceInstant::ZERO, "local flush");

        assert_eq!(manager.current(), Epoch::new(9));
        assert_eq!(
            frame,
            ControlFrame::Flush {
                epoch: Epoch::new(7),
                at: VoiceInstant::ZERO,
                reason: "local flush".to_owned(),
            }
        );
    }

    #[test]
    fn epoch_overflow_returns_internal_error() {
        let mut manager = EpochManager::with_current(Epoch::new(u64::MAX));

        let error = manager.interrupt().expect_err("overflow must be rejected");

        assert_eq!(error.kind, VoiceErrorKind::Internal);
        assert_eq!(manager.current(), Epoch::new(u64::MAX));
    }
}
