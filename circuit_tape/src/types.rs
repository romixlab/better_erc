//! Compares the record types in a file with those of this program.
//!
//! A version number does not decide it: two builds of one version can have different types. The types themselves do.

use crate::records as r;
use shrink_wrap::prelude::UNib32;
use std::collections::HashSet;
use std::fmt;
use ww_self::{ApiBundleOwned, FieldOwned, FieldsOwned, TypeLocationOwned, TypeOwned};

/// How the record types of a file stand to those of this program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fit {
    /// They are the same bytes.
    Same,
    /// They have a part of what this program has.
    Part,
    /// They have all that this program has, and maybe more.
    All,
    /// Each side has something that the other has not.
    Apart,
    /// The file does not say what its types are.
    Unstated,
}

impl Fit {
    /// Whether a record can hold something that this program has no place for.
    pub(crate) fn can_hide(self) -> bool {
        !matches!(self, Fit::Same | Fit::Part)
    }
}

/// Two types that read the same bytes as different things.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Conflict {
    /// The field or the kind, such as `Resistor.noise`.
    at: String,
}

impl fmt::Display for Conflict {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} is another thing in the file", self.at)
    }
}

impl std::error::Error for Conflict {}

/// The types of this program as a file describes them.
pub(crate) fn ours() -> Option<ApiBundleOwned> {
    read(r::SOURCE_BUNDLE)
}

/// Reads a description, checks it, and writes out the generic types that it uses.
pub(crate) fn read(bundle: &[u8]) -> Option<ApiBundleOwned> {
    use shrink_wrap::prelude::*;
    let mut bundle = ApiBundleOwned::from_ww_bytes_owned(bundle).ok()?;
    ww_self::generics::prepare(&mut bundle).ok()?;
    Some(bundle)
}

/// The type of the name in a description.
pub(crate) fn find(bundle: &ApiBundleOwned, name: &str) -> Option<TypeOwned> {
    let at = bundle.types.iter().position(|t| match t {
        TypeLocationOwned::InLine { ty, .. } => name_of(ty) == Some(name),
        _ => false,
    })?;
    Some(TypeOwned::OutOfLine {
        type_idx: UNib32(u32::try_from(at).ok()?),
    })
}

/// Compares the type `entry` of both sides with everything that it is made of.
pub(crate) fn compare(
    ours: (&ApiBundleOwned, &TypeOwned),
    theirs: (&ApiBundleOwned, &TypeOwned),
) -> Result<Fit, Conflict> {
    let mut c = Comparison {
        ours: ours.0,
        theirs: theirs.0,
        met: HashSet::new(),
        open: vec![(ours.1.clone(), theirs.1.clone(), String::new())],
        we_have_more: false,
        they_have_more: false,
    };
    while let Some((a, b, at)) = c.open.pop() {
        c.types(a, b, at)?;
    }
    Ok(match (c.we_have_more, c.they_have_more) {
        (true, false) => Fit::Part,
        (false, _) => Fit::All,
        (true, true) => Fit::Apart,
    })
}

struct Comparison<'a> {
    ours: &'a ApiBundleOwned,
    theirs: &'a ApiBundleOwned,
    /// Pairs of definitions compared before: a type can hold itself.
    met: HashSet<(u32, u32)>,
    /// Pairs still to compare, and where they are.
    open: Vec<(TypeOwned, TypeOwned, String)>,
    we_have_more: bool,
    they_have_more: bool,
}

impl Comparison<'_> {
    fn types(&mut self, ours: TypeOwned, theirs: TypeOwned, at: String) -> Result<(), Conflict> {
        use TypeOwned as T;
        let conflict = || Conflict { at: at.clone() };
        match (ours, theirs) {
            (T::OutOfLine { type_idx: a }, T::OutOfLine { type_idx: b }) => {
                if self.met.insert((a.0, b.0)) {
                    let of =
                        |bundle: &ApiBundleOwned, at: UNib32| match bundle.types.get(at.0 as usize)
                        {
                            Some(TypeLocationOwned::InLine { ty, .. }) => Some(ty.clone()),
                            _ => None,
                        };
                    let (Some(a), Some(b)) = (of(self.ours, a), of(self.theirs, b)) else {
                        return Err(conflict());
                    };
                    self.open.push((a, b, at));
                }
                Ok(())
            }
            (T::Struct(a), T::Struct(b)) => self.fields(&a.ident, &a.fields, &b.fields),
            (T::Enum(a), T::Enum(b)) => {
                if a.repr != b.repr {
                    return Err(conflict());
                }
                for v in &a.variants {
                    let same = b.variants.iter().find(|w| w.discriminant == v.discriminant);
                    let Some(w) = same else {
                        self.we_have_more = true;
                        continue;
                    };
                    let at = format!("{}::{}", a.ident, v.ident);
                    if v.ident != w.ident {
                        return Err(Conflict { at });
                    }
                    self.fields(&at, &v.fields, &w.fields)?;
                }
                let known = |d| a.variants.iter().any(|v| v.discriminant == d);
                self.they_have_more |= b.variants.iter().any(|w| !known(w.discriminant));
                Ok(())
            }
            (T::Vec(a), T::Vec(b))
            | (T::Box(a), T::Box(b))
            | (T::Option { some_ty: a }, T::Option { some_ty: b }) => {
                self.open.push((*a, *b, at));
                Ok(())
            }
            (T::Array { len: n, ty: a }, T::Array { len: m, ty: b })
            | (T::MaxLen { max_len: n, ty: a }, T::MaxLen { max_len: m, ty: b })
                if n == m =>
            {
                self.open.push((*a, *b, at));
                Ok(())
            }
            (T::Tuple(a), T::Tuple(b)) if a.len() == b.len() => {
                let pairs = a.into_iter().zip(b);
                self.open.extend(pairs.map(|(a, b)| (a, b, at.clone())));
                Ok(())
            }
            (a, b) if a == b => Ok(()),
            _ => Err(conflict()),
        }
    }

    /// Fields are read by their place, so each has to be the same field on both sides, up to the end of one.
    fn fields(
        &mut self,
        of: &str,
        ours: &FieldsOwned,
        theirs: &FieldsOwned,
    ) -> Result<(), Conflict> {
        let list = |f: &FieldsOwned| -> Vec<FieldOwned> {
            match f {
                FieldsOwned::Named(f) | FieldsOwned::Unnamed(f) => f.clone(),
                FieldsOwned::Unit => Vec::new(),
            }
        };
        let (a, b) = (list(ours), list(theirs));
        self.we_have_more |= a.len() > b.len();
        self.they_have_more |= b.len() > a.len();
        for (i, (a, b)) in a.into_iter().zip(b).enumerate() {
            let name = b.ident.clone().unwrap_or_else(|| i.to_string());
            let at = format!("{of}.{name}");
            if a.ident != b.ident {
                return Err(Conflict { at });
            }
            self.open.push((a.ty, b.ty, at));
        }
        Ok(())
    }
}

fn name_of(ty: &TypeOwned) -> Option<&str> {
    match ty {
        TypeOwned::Struct(s) => Some(&s.ident),
        TypeOwned::Enum(e) => Some(&e.ident),
        _ => None,
    }
}
