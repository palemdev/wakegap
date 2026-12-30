use super::*;

fn names() -> Vec<String> {
    vec![String::from("First shift"), String::from("Rush hour")]
}

fn result(rating: u32, delay: u64) -> Result {
    Result { rating, delay }
}

#[test]
fn only_a_better_result_counts() {
    let mut results = Results::read("", &names());
    assert!(results.has_sound && results.best("Rush hour").is_none());
    for (new, is_best) in [(result(0, 1), false), (result(1, 50), true), (result(1, 60), false), (result(2, 200), true), (result(1, 10), false), (result(2, 200), false), (result(2, 199), true)] {
        assert!(results.add("Rush hour", new) == is_best);
    }
    assert!(results.best("Rush hour") == Some(result(2, 199)) && results.best("First shift").is_none());
}

#[test]
fn what_is_written_is_read_again_with_what_others_wrote() {
    let mut results = Results::read("[Later shift]\nrating = 2\nstars = 7\n", &names());
    results.has_sound = false;
    results.add("First shift", result(3, 40));
    let text = results.write();
    let again = Results::read(&text, &names());
    assert!(!again.has_sound && again.best("First shift") == Some(result(3, 40)));
    assert!(text.contains("stars = 7") && again.write() == text);
}

#[test]
fn any_text_is_fine() {
    let good = "[settings]\nsound = off\n[Rush hour]\nrating = 9\ndelay = -4\n[First shift]\nrating = NaN\n[Rush hour]\nx\n";
    for cut in 0..good.len() {
        let results = Results::read(&good[..cut], &names());
        assert!(results.best("Rush hour").is_none_or(|best| best.rating <= MOST));
        Results::read(&results.write(), &names());
    }
}

#[test]
fn a_shift_that_nobody_guided_gets_nothing() {
    let mut shift = Shift::first();
    assert!(Result::of(&shift, &shift).rating == 0);
    while !shift.is_over() {
        shift.step();
    }
    assert!(Result::of(&shift, &shift).rating == 0);
}
