//! A model read back from a stored session, its matrices not the shape
//! this build's `Hmm::STATES` gives them (another version's, a file
//! edited or cut short), predicts nothing; it never panics.

use i3tui_core::hmm::Hmm;

fn stored(states: usize) -> Hmm {
    let row = |n: usize| vec![1.0 / f64::from(u32::try_from(n).unwrap_or(u32::MAX)); n];
    Hmm {
        vocabulary: vec!["open".to_owned(), "kill".to_owned(), "other".to_owned()],
        start: row(states),
        transitions: vec![row(states); states],
        emissions: vec![row(3); states],
        fitted_on: 40,
    }
}

#[test]
fn a_stored_model_of_another_shape_never_panics() {
    let hmm = stored(Hmm::STATES - 2);
    let recent = vec!["open".to_owned()];
    let result = std::panic::catch_unwind(|| hmm.predict(&recent));
    assert!(
        result.is_ok(),
        "predict panicked on a stored model of {} states",
        Hmm::STATES - 2
    );
}

#[test]
fn a_stored_model_with_no_matrices_never_panics() {
    let hmm = Hmm {
        vocabulary: vec!["open".to_owned(), "other".to_owned()],
        ..Hmm::default()
    };
    let recent = vec!["open".to_owned()];
    let result = std::panic::catch_unwind(|| hmm.predict(&recent));
    assert!(
        result.is_ok(),
        "predict panicked on a model with a vocabulary and no matrices"
    );
}
