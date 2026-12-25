//! Files of builds whose record types differ from these under the same version number.
//!
//! The other build is made here: the description of the types is changed and records are written with it.

use super::*;
use circuit_model::text;
use ww_self::{ApiBundleOwned, FieldOwned, FieldsOwned, TypeLocationOwned, TypeOwned, ValueOwned};
use ww_self::{ItemStructOwned, VariantOwned};

const TEXT: &str = r#"
[[part]]
name = "T"
[[part.circuit.resistor]]
name = "R1"
between = ["a", "b"]
ohms = 1000
[[part.circuit.resistor]]
name = "R2"
between = ["b", "c"]
ohms = 2000
"#;

fn library() -> Library {
    text::read(TEXT).unwrap().library
}

fn structure<'a>(bundle: &'a mut ApiBundleOwned, name: &str) -> &'a mut ItemStructOwned {
    let found = bundle.types.iter_mut().find_map(|t| match t {
        TypeLocationOwned::InLine {
            ty: TypeOwned::Struct(s),
            ..
        } if s.ident == name => Some(s),
        _ => None,
    });
    found.unwrap()
}

fn fields<'a>(bundle: &'a mut ApiBundleOwned, name: &str) -> &'a mut Vec<FieldOwned> {
    match &mut structure(bundle, name).fields {
        FieldsOwned::Named(f) => f,
        _ => unreachable!("{name} has named fields"),
    }
}

fn add_noise(bundle: &mut ApiBundleOwned) {
    let mut field = fields(bundle, "Resistor")[0].clone();
    field.ident = Some("noise".into());
    field.default = Some(ValueOwned::Option(None));
    field.ty = TypeOwned::Option {
        some_ty: Box::new(TypeOwned::Bool),
    };
    fields(bundle, "Resistor").push(field);
}

fn add_kind(bundle: &mut ApiBundleOwned) {
    let kinds = bundle.types.iter_mut().find_map(|t| match t {
        TypeLocationOwned::InLine {
            ty: TypeOwned::Enum(e),
            ..
        } if e.ident == "Body" => Some(&mut e.variants),
        _ => None,
    });
    let kinds = kinds.unwrap();
    let next = kinds.iter().map(|v| v.discriminant.0).max().unwrap() + 1;
    kinds.push(VariantOwned {
        docs: Vec::new(),
        ident: "Memristor".into(),
        fields: FieldsOwned::Unit,
        discriminant: UNib32(next),
        since: None,
    });
}

/// The library as another build writes it, after `change` to the types and `tweak` to the record of `R1`.
fn foreign(
    change: impl FnOnce(&mut ApiBundleOwned),
    tweak: impl FnOnce(&mut serde_json::Value),
) -> Vec<u8> {
    let mut bundle = ApiBundleOwned::from_ww_bytes_owned(r::SOURCE_BUNDLE).unwrap();
    change(&mut bundle);
    let bundle = bundle.to_ww_bytes_owned().unwrap();
    let theirs = Description::read(&bundle, ENTRY).unwrap();
    let ours = Description::read(r::SOURCE_BUNDLE, ENTRY).unwrap();
    let mut records = wanted(&library(), &BTreeMap::new()).unwrap();
    let r1 = records.iter_mut().find_map(|(_, v)| {
        let v = v.as_mut().unwrap();
        let shown = ours.show(v).unwrap();
        (shown["Object"]["name"] == "R1").then_some((v, shown))
    });
    let (record, mut shown) = r1.unwrap();
    tweak(&mut shown["Object"]);
    let value = ww_json::from_json(&shown, &theirs.entry, &theirs.bundle).unwrap();
    *record = value
        .ser_shrink_wrap_dyn(&theirs.entry, &theirs.bundle)
        .unwrap();
    let types = Types {
        hash: ww_self::hash::api_hash(&bundle),
        bundle: &bundle,
    };
    begin(&types, &records).unwrap()
}

fn with_noise(o: &mut serde_json::Value) {
    o["body"]["Resistor"]["noise"] = true.into();
}

fn object<'a>(l: &'a mut Library, name: &str) -> &'a mut Object {
    let mut objects = l.circuits[0].objects.iter_mut();
    objects.find(|o| o.name == name).unwrap()
}

#[test]
fn ours_reads() {
    assert!(types::find(&types::ours().unwrap(), ENTRY).is_some());
}

#[test]
fn a_field_of_another_build_of_this_version_is_not_dropped() {
    let file = foreign(add_noise, with_noise);
    let mut o = open(&file).unwrap();
    assert_eq!((o.losses.len(), o.notes.len()), (0, 0), "{o:?}");
    let r1 = object(&mut o.library, "R1").clone();
    assert!(
        r1.unread.as_ref().unwrap().shown.contains("noise"),
        "{r1:?}"
    );
    assert!(object(&mut o.library, "R2").unread.is_none());

    let mut changed = o.library.clone();
    object(&mut changed, "R1").doc = "p. 3".into();
    assert!(matches!(update(&file, &changed), Err(Error::Newer { .. })));
    assert!(
        matches!(create(&o.library), Err(Error::Newer { .. })),
        "a new file would describe the types of this build"
    );
    assert!(update(&file, &o.library).unwrap() == file, "no change");
    object(&mut o.library, "R2").doc = "p. 3".into();
    let edited = open(&update(&file, &o.library).unwrap()).unwrap();
    assert!(edited.library == o.library, "R1 came through as it was");
    o.library.circuits[0].objects.retain(|o| o.name != "R1");
    let edited = open(&update(&file, &o.library).unwrap()).unwrap();
    assert!(edited.library == o.library, "R1 can go");

    let shown = text::write(&open(&file).unwrap().library);
    assert!(shown.contains("noise"), "{shown}");
    assert!(
        text::read(&shown).is_err(),
        "text with unread fields would lose them in a file"
    );
}

#[test]
fn a_kind_of_another_build_of_this_version_is_not_dropped() {
    let file = foreign(add_kind, |o| o["body"] = "Memristor".into());
    let mut o = open(&file).unwrap();
    let r1 = object(&mut o.library, "R1");
    assert_eq!(r1.body.word(), "Memristor");
    assert!(r1.unread.is_some());
    r1.doc = "p. 3".into();
    assert!(matches!(
        update(&file, &o.library),
        Err(Error::Newer { .. })
    ));
}

#[test]
fn a_file_that_has_more_and_less_is_read_but_not_changed() {
    let change = |b: &mut ApiBundleOwned| {
        add_noise(b);
        fields(b, "Inductor").pop();
    };
    let file = foreign(change, with_noise);
    let mut o = open(&file).unwrap();
    assert_eq!((o.losses.len(), o.notes.len()), (0, 1), "{o:?}");
    assert!(update(&file, &o.library).unwrap() == file);
    object(&mut o.library, "R2").doc = "p. 3".into();
    assert!(matches!(update(&file, &o.library), Err(Error::Apart)));
}

#[test]
fn a_file_with_less_takes_the_types_of_this_build() {
    let less = |b: &mut ApiBundleOwned| drop(fields(b, "Inductor").pop());
    let file = foreign(less, |_| ());
    let mut o = open(&file).unwrap();
    object(&mut o.library, "R1").doc = "p. 3".into();
    let file = update(&file, &o.library).unwrap();
    assert_eq!(read(&file, None).unwrap().fit, Fit::Same);
}

#[test]
fn other_words_in_the_description_change_nothing() {
    let words = |b: &mut ApiBundleOwned| structure(b, "Resistor").docs = vec!["Other words".into()];
    let file = foreign(words, |_| ());
    let mut o = open(&file).unwrap();
    assert!(o.library == library(), "{o:?}");
    object(&mut o.library, "R1").doc = "p. 3".into();
    assert!(open(&update(&file, &o.library).unwrap()).unwrap().library == o.library);
}

#[test]
fn another_field_in_the_same_place_is_refused() {
    let rename = |b: &mut ApiBundleOwned| fields(b, "Resistor")[2].ident = Some("siemens".into());
    let swap = |o: &mut serde_json::Value| {
        let r = o["body"]["Resistor"].as_object_mut().unwrap();
        let ohms = r.remove("ohms").unwrap();
        r.insert("siemens".into(), ohms);
    };
    let e = open(&foreign(rename, swap)).unwrap_err();
    assert_eq!(
        e.to_string(),
        "the file is of another line of versions: Resistor.siemens is another thing in the file"
    );
}
