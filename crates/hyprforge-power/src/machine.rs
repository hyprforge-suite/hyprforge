//! Which of the machine's power actions to offer, decided from what
//! logind says.
//!
//! A lock or login screen has nobody who can answer a polkit prompt, and
//! there is no polkit agent before login at all. So the only answer worth
//! offering is `yes`; `challenge` would be refused anyway because the call
//! goes out non-interactively. And a logind that cannot be reached offers
//! nothing — never an error on a screen where nobody can act on one.

use crate::backend::MachineBackend;
use crate::types::{MachineAction, MachineError, Permission};

/// Which actions to offer: those whose answer needs no prompt, in the
/// order asked.
pub fn allowed(answers: &[(MachineAction, Permission)]) -> Vec<MachineAction> {
    answers
        .iter()
        .filter(|(_, permission)| permission.without_a_prompt())
        .map(|(action, _)| *action)
        .collect()
}

/// Asks about each of `wanted`, in order. An action whose question failed
/// is left out. Once a call returns `Unavailable` or `TimedOut`, the
/// remaining actions are not asked, so a wedged logind costs one bound and
/// not one per action. Never an error: "logind could not say" offers
/// nothing.
pub async fn allowed_now<B: MachineBackend + ?Sized>(
    backend: &B,
    wanted: &[MachineAction],
) -> Vec<MachineAction> {
    let mut answers = Vec::with_capacity(wanted.len());
    for &action in wanted {
        match backend.can(action).await {
            Ok(permission) => answers.push((action, permission)),
            // logind is not there, or stopped answering: the next question
            // would cost another bound for the same result.
            Err(MachineError::Unavailable | MachineError::TimedOut(_)) => break,
            // Answered, but not usefully: this one is left out, the rest
            // are still worth asking.
            Err(MachineError::Refused(_)) => {}
        }
    }
    allowed(&answers)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::mock::MockMachine;
    use std::time::Duration;

    #[test]
    fn a_challenge_is_never_offered_because_nobody_at_the_screen_can_answer_it() {
        let answers = [
            (MachineAction::Reboot, Permission::Challenge),
            (MachineAction::PowerOff, Permission::ChallengeInhibitorBlocked),
            (MachineAction::Suspend, Permission::Yes),
        ];
        assert_eq!(allowed(&answers), vec![MachineAction::Suspend]);
    }

    #[test]
    fn an_unknown_answer_is_dropped() {
        let answers = [(MachineAction::Reboot, Permission::parse("maybe"))];
        assert!(allowed(&answers).is_empty());
    }

    #[test]
    fn what_is_offered_keeps_the_order_it_was_asked_in() {
        let answers = [
            (MachineAction::PowerOff, Permission::Yes),
            (MachineAction::Suspend, Permission::Yes),
            (MachineAction::Reboot, Permission::Yes),
        ];
        assert_eq!(
            allowed(&answers),
            vec![MachineAction::PowerOff, MachineAction::Suspend, MachineAction::Reboot]
        );
    }

    #[tokio::test]
    async fn a_logind_that_is_not_running_offers_nothing_and_is_not_an_error() {
        let backend = MockMachine::new();
        *backend.error.lock().unwrap() = Some(MachineError::Unavailable);
        assert!(allowed_now(&backend, &MachineAction::ALL).await.is_empty());
    }

    #[tokio::test]
    async fn a_logind_that_stops_answering_is_asked_once_not_once_per_action() {
        let backend = MockMachine::new();
        *backend.error.lock().unwrap() = Some(MachineError::TimedOut(Duration::from_secs(5)));
        let offered =
            allowed_now(&backend, &[MachineAction::Reboot, MachineAction::PowerOff]).await;
        assert!(offered.is_empty());
        assert_eq!(*backend.asked.lock().unwrap(), 1);
    }

    #[tokio::test]
    async fn an_action_logind_cannot_answer_about_is_left_out_and_the_others_still_offered() {
        let backend = MockMachine::new();
        backend.answers.lock().unwrap().insert(MachineAction::PowerOff, Permission::Yes);
        let offered =
            allowed_now(&backend, &[MachineAction::Reboot, MachineAction::PowerOff]).await;
        assert_eq!(offered, vec![MachineAction::PowerOff]);
        assert_eq!(*backend.asked.lock().unwrap(), 2);
    }

    #[tokio::test]
    async fn asking_never_performs_anything() {
        let backend = MockMachine::new();
        for a in MachineAction::ALL {
            backend.answers.lock().unwrap().insert(a, Permission::Yes);
        }
        let _ = allowed_now(&backend, &MachineAction::ALL).await;
        assert!(backend.performed.lock().unwrap().is_empty());
    }
}
