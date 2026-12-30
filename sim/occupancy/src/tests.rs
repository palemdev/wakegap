//! Checks that use no contract. Stock Rust runs them too, on the copy from `stock.py --test`.

use crate::{Kind, Report, Use, clashes, grant, release};

const KINDS: [Kind; 4] = [Kind::Landing, Kind::RollingOut, Kind::LinedUp, Kind::TakingOff];

#[test]
fn only_lining_up_behind_somebody_goes_together() {
    for one in KINDS {
        for other in KINDS {
            assert!(clashes(one, other) == clashes(other, one));
            let is_behind = |one, other| one == Kind::LinedUp && matches!(other, Kind::RollingOut | Kind::TakingOff);
            assert!(clashes(one, other) != (is_behind(one, other) || is_behind(other, one)));
        }
    }
}

#[test]
fn a_clash_is_reported_and_a_new_clearance_replaces_the_old_one() {
    let (mut uses, mut reports) = (Vec::new(), Vec::new());
    grant(&mut uses, &mut reports, Use { id: 1, kind: Kind::Landing });
    grant(&mut uses, &mut reports, Use { id: 1, kind: Kind::RollingOut });
    grant(&mut uses, &mut reports, Use { id: 2, kind: Kind::LinedUp });
    assert!(uses.len() == 2 && reports.is_empty());
    grant(&mut uses, &mut reports, Use { id: 2, kind: Kind::TakingOff });
    assert!(uses.len() == 2 && reports == [Report { one: 1, other: 2 }]);
    release(&mut uses, 1);
    assert!(uses == [Use { id: 2, kind: Kind::TakingOff }]);
    release(&mut uses, 7);
    release(&mut uses, 2);
    assert!(uses.is_empty() && reports.len() == 1);
}

#[test]
fn whatever_is_granted_any_two_that_clash_are_reported() {
    let mut word = 9u64;
    let mut next = |limit: u64| {
        word = word.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (word >> 33) % limit
    };
    for _ in 0..200 {
        let (mut uses, mut reports): (Vec<Use>, Vec<Report>) = (Vec::new(), Vec::new());
        for _ in 0..30 {
            let id = next(6) as u32;
            if next(4) == 0 {
                release(&mut uses, id);
            } else {
                grant(&mut uses, &mut reports, Use { id, kind: KINDS[next(4) as usize] });
            }
            for i in 0..uses.len() {
                for j in 0..i {
                    assert!(uses[i].id != uses[j].id);
                    let report = Report { one: uses[j].id, other: uses[i].id };
                    assert!(!clashes(uses[j].kind, uses[i].kind) || reports.contains(&report));
                }
            }
        }
    }
}
