use crate::{CHIPS, library};
use circuit_model::{Body, Object, ObjectId, Quantity};
use circuit_tape::{Error, create, open, open_at, update};
use exact_units::units::Ohm;

#[test]
fn an_edit_appends_and_the_state_before_stays() {
    let first = library(CHIPS);
    let file = create(&first).unwrap();
    assert!(
        update(&file, &first).unwrap() == file,
        "no change, but other bytes"
    );

    let mut second = first.clone();
    let pull = second.circuits[2]
        .objects
        .iter_mut()
        .find_map(|o| match &mut o.body {
            Body::Resistor(r) => Some(r),
            _ => None,
        });
    pull.unwrap().ohms = Some(Quantity::<Ohm>::exactly(
        exact_units::Fixed::try_new(4700.0).unwrap(),
    ));
    let edited = update(&file, &second).unwrap();
    // The first edit also writes the type description a second time, the next one only its record
    assert!(
        edited.len() < file.len() + 32 * 1024,
        "{} -> {}",
        file.len(),
        edited.len()
    );
    second.circuits[0].title = "once more".into();
    let again = update(&edited, &second).unwrap();
    assert!(
        again.len() <= edited.len() + 8 * 1024,
        "{} -> {}",
        edited.len(),
        again.len()
    );
    second.circuits[0].title = first.circuits[0].title.clone();
    let now = open(&edited).unwrap();
    assert_eq!((now.edit, now.losses.len()), (1, 0));
    assert!(now.library == second);
    assert!(open_at(&edited, 0).unwrap().library == first);
    assert!(matches!(open_at(&edited, 2), Err(Error::NoEdit(2))));
}

#[test]
fn objects_are_removed_inserted_and_moved() {
    let first = library(CHIPS);
    let mut file = create(&first).unwrap();
    let mut l = first.clone();
    let objects = &mut l.circuits[1].objects;
    let last = objects.pop().unwrap();
    file = update(&file, &l).unwrap();
    assert!(open(&file).unwrap().library == l, "after the removal");

    let objects = &mut l.circuits[1].objects;
    let mut copy: Object = last;
    copy.id = ObjectId(7);
    copy.within = None;
    if let Body::Zener(z) = &mut copy.body {
        let gnd = z.anode.clone();
        z.cathode = gnd;
    }
    objects.insert(20, copy);
    file = update(&file, &l).unwrap();
    assert!(open(&file).unwrap().library == l, "after the insertion");

    l.circuits.swap(0, 2);
    file = update(&file, &l).unwrap();
    let now = open(&file).unwrap();
    assert!(now.library == l, "after the move");
    assert_eq!(now.edit, 3);
    assert!(open_at(&file, 0).unwrap().library == first);
}
