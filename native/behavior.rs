//! Host-side behavior tests of the exact production modules, with a faultable disk.
#[path = "src/journal.rs"]
mod journal;
#[path = "src/metamodel.rs"]
mod metamodel;
fn line(_: std::fmt::Arguments<'_>) {}
mod disk {
    use std::cell::RefCell;
    struct Device {
        sectors: [[u8; 512]; 64],
        fault: Option<(usize, bool)>,
        calls: usize,
    }
    thread_local! {static D:RefCell<Device>=RefCell::new(Device{sectors:[[0;512];64],fault:None,calls:0});}
    pub fn reset() {
        D.with(|d| {
            *d.borrow_mut() = Device {
                sectors: [[0; 512]; 64],
                fault: None,
                calls: 0,
            };
        });
    }
    pub fn fault(call: usize, torn: bool) {
        D.with(|d| {
            let mut d = d.borrow_mut();
            d.calls = 0;
            d.fault = Some((call, torn));
        });
    }
    pub fn clear() {
        D.with(|d| d.borrow_mut().fault = None);
    }
    pub fn snapshot() -> [[u8; 512]; 64] {
        D.with(|d| d.borrow().sectors)
    }
    pub fn read(slot: u32) -> Result<[u8; 512], ()> {
        D.with(|d| {
            let mut d = d.borrow_mut();
            d.calls += 1;
            if d.fault.is_some_and(|(n, _)| n == d.calls) {
                return Err(());
            }
            d.sectors.get(slot as usize).copied().ok_or(())
        })
    }
    pub fn write(slot: u32, data: &[u8; 512]) -> Result<(), ()> {
        D.with(|d| {
            let mut d = d.borrow_mut();
            d.calls += 1;
            let fault = d.fault.filter(|(n, _)| *n == d.calls);
            let dest = d.sectors.get_mut(slot as usize).ok_or(())?;
            match fault {
                Some((_, true)) => {
                    dest[..24].copy_from_slice(&data[..24]);
                    Err(())
                }
                Some((_, false)) => Err(()),
                None => {
                    *dest = *data;
                    Ok(())
                }
            }
        })
    }
}
fn fresh() -> journal::State {
    disk::reset();
    journal::recover().unwrap()
}
fn values(s: journal::State) -> [u64; 3] {
    [1, 2, 3].map(|id| metamodel::resolve(s, id).unwrap())
}

#[test]
fn financial_live_and_contract_baseline() {
    let mut s = fresh();
    for (rev, amount) in [(2, 0), (3, 72500), (4, 999_999_999), (5, 1)] {
        s = journal::append(s, rev - 1, amount, 1).unwrap();
        assert_eq!(s.revision, rev);
        assert_eq!(values(s), [amount, amount, 50000]);
        assert_eq!(values(journal::recover().unwrap()), values(s));
    }
    assert_eq!(journal::historical(s, 3), Ok(72500));
    assert_eq!(metamodel::impact(1), 1 << 2);
    assert_eq!(metamodel::impact(2), 0);
}
#[test]
fn stale_and_unauthorized_mutations_are_side_effect_free() {
    let s = fresh();
    let before = disk::snapshot();
    for (expected, value, actor) in [
        (0, 60000, 1),
        (2, 60000, 1),
        (1, 60000, 0),
        (1, 60000, 2),
        (1, 60000, 1 + (1u64 << 32)),
        (1, 1_000_000_000, 1),
    ] {
        assert!(journal::append(s, expected, value, actor).is_err());
        assert_eq!(disk::snapshot(), before);
    }
    assert!(!metamodel::writable(2, 1, 10));
    assert!(!metamodel::writable(3, 1, 10));
    assert!(!metamodel::writable(99, 1, 10));
    assert!(metamodel::resolve(s, 99).is_err());
    assert!(journal::historical(s, 0).is_err());
    assert!(journal::historical(s, 2).is_err());
}
#[test]
fn competing_updates_use_revision_precondition() {
    let old = fresh();
    let next = journal::append(old, 1, 60000, 1).unwrap();
    let before = disk::snapshot();
    assert!(journal::append(next, 1, 70000, 1).is_err());
    assert!(journal::append(old, 1, 70000, 1).is_err()); // occupied slot
    assert_eq!(disk::snapshot(), before);
    assert_eq!(values(journal::recover().unwrap()), [60000, 60000, 50000]);
}
#[test]
fn capacity_boundary_preserves_history() {
    let mut s = fresh();
    for rev in 2..=64 {
        s = journal::append(s, rev - 1, rev, 1).unwrap();
    }
    let before = disk::snapshot();
    assert!(journal::append(s, 64, 65, 1).is_err());
    assert_eq!(disk::snapshot(), before);
    assert_eq!(journal::recover().unwrap().revision, 64);
    assert_eq!(journal::historical(s, 1), Ok(50000));
    assert_eq!(journal::historical(s, 64), Ok(64));
}
#[test]
fn failure_before_write_does_not_mutate_disk() {
    for call in [1, 2] {
        let s = fresh();
        let before = disk::snapshot();
        disk::fault(call, false);
        assert!(journal::append(s, 1, 60000, 1).is_err());
        disk::clear();
        assert_eq!(disk::snapshot(), before);
        assert_eq!(journal::recover().unwrap().revision, 1);
    }
}
#[test]
fn ambiguous_readback_failure_recovers_durable_write() {
    let s = fresh();
    disk::fault(3, false);
    assert!(journal::append(s, 1, 60000, 1).is_err());
    disk::clear();
    let recovered = journal::recover().unwrap();
    assert_eq!(recovered.revision, 2);
    assert_eq!(values(recovered), [60000, 60000, 50000]);
    assert!(journal::append(s, 1, 70000, 1).is_err());
}
#[test]
fn torn_write_refuses_recovery_without_repair() {
    let s = fresh();
    disk::fault(2, true);
    assert!(journal::append(s, 1, 60000, 1).is_err());
    disk::clear();
    let before = disk::snapshot();
    assert!(journal::recover().is_err());
    assert_eq!(disk::snapshot(), before);
}
#[test]
fn recovery_read_error_preserves_media() {
    let s = fresh();
    journal::append(s, 1, 60000, 1).unwrap();
    let before = disk::snapshot();
    for call in [1, 2, 64] {
        disk::fault(call, false);
        assert!(journal::recover().is_err());
        disk::clear();
        assert_eq!(disk::snapshot(), before);
    }
}

#[test]
fn project_progress_and_engineering_result_are_independent() {
    let mut s = fresh();
    s = journal::put_extra(s, 4, 1, 0, 25, 1).unwrap();
    s = journal::put_extra(s, 5, 2, 0, 1, 1).unwrap();
    s = journal::put_extra(s, 4, 1, 2, 75, 1).unwrap();
    let before = disk::snapshot();
    for (id, kind, rev, value, actor) in [
        (4, 1, 2, 80, 1),
        (4, 2, 4, 1, 1),
        (5, 2, 3, 2, 1),
        (5, 2, 3, 0, 2),
        (6, 1, 0, 101, 1),
        (2, 1, 0, 10, 1),
    ] {
        assert!(journal::put_extra(s, id, kind, rev, value, actor).is_err());
        assert_eq!(disk::snapshot(), before);
    }
    let s = journal::recover().unwrap();
    assert_eq!(journal::get_extra(s, 4), Ok(Some((4, 1, 75))));
    assert_eq!(journal::get_extra(s, 5), Ok(Some((3, 2, 1))));
    assert_eq!(values(s), [50000, 50000, 50000]);
    sassert_noop(s);
}
fn sassert_noop(s: journal::State) {
    assert_eq!(journal::get_extra(s, 6), Ok(None));
    assert!(journal::historical(s, 2).is_err());
}
