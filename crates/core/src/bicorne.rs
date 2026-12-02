use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BicorneSkill {
    Combat,
    Discretion,
    Erudition,
    Expression,
    Gaillardise,
    Observation,
    Rustique,
    SavoirFaire,
}

impl BicorneSkill {
    pub const ALL: [Self; 8] = [
        Self::Combat,
        Self::Discretion,
        Self::Erudition,
        Self::Expression,
        Self::Gaillardise,
        Self::Observation,
        Self::Rustique,
        Self::SavoirFaire,
    ];

    pub fn index(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Attribute {
    Reflexes,
    Defense,
    Volonte,
}

impl Attribute {
    pub const ALL: [Self; 3] = [Self::Reflexes, Self::Defense, Self::Volonte];

    pub fn index(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Specialisation {
    pub skill: BicorneSkill,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trait {
    pub name: String,
    pub negative: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WoundKind {
    Scratch,
    Light,
    Serious,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WoundBox {
    pub kind: WoundKind,
    pub face: Option<u8>,
    pub checked: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Anomaly {
    pub text: String,
    pub revealed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BicorneSheet {
    pub skills: [u8; 8],
    pub attributes: [u8; 3],
    pub specialisations: Vec<Specialisation>,
    pub traits: Vec<Trait>,
    pub filouterie: u8,
    pub filouterie_max: u8,
    pub wounds: Vec<WoundBox>,
    pub anomaly: Anomaly,
}

const MAX_TEXT: usize = 120;
const MAX_ANOMALY: usize = 4000;
const MAX_LIST: usize = 40;

impl Default for BicorneSheet {
    fn default() -> Self {
        let b = |kind, face| WoundBox {
            kind,
            face,
            checked: false,
        };
        let mut wounds = vec![b(WoundKind::Scratch, None); 6];
        wounds.extend([2, 3, 4].map(|f| b(WoundKind::Light, Some(f))));
        wounds.extend([5, 6].map(|f| b(WoundKind::Serious, Some(f))));
        Self {
            skills: [0; 8],
            attributes: [0; 3],
            specialisations: Vec::new(),
            traits: Vec::new(),
            filouterie: 0,
            filouterie_max: 0,
            wounds,
            anomaly: Anomaly::default(),
        }
    }
}

impl BicorneSheet {
    pub fn is_valid(&self) -> bool {
        let text = |s: &str| {
            let n = s.chars().count();
            (1..=MAX_TEXT).contains(&n) && !s.trim().is_empty()
        };
        self.skills.iter().all(|s| *s <= 20)
            && self.attributes.iter().all(|a| *a <= 40)
            && self.specialisations.len() <= MAX_LIST
            && self.specialisations.iter().all(|s| text(&s.name))
            && self.traits.len() <= MAX_LIST
            && self.traits.iter().all(|t| text(&t.name))
            && self.filouterie_max <= 20
            && self.filouterie <= self.filouterie_max
            && self.wounds.len() <= MAX_LIST
            && self
                .wounds
                .iter()
                .all(|w| w.face.is_none_or(|f| (1..=6).contains(&f)))
            && self.anomaly.text.len() <= MAX_ANOMALY
    }

    pub fn wound_face(&self) -> Option<u8> {
        self.wounds
            .iter()
            .filter(|w| w.checked)
            .filter_map(|w| w.face)
            .max()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sheets_are_bounded() {
        let mut s = BicorneSheet::default();
        assert!(s.is_valid());
        s.filouterie_max = 3;
        s.filouterie = 4;
        assert!(!s.is_valid(), "Filouterie never exceeds its maximum");
        s.filouterie = 3;
        s.wounds[0].face = Some(7);
        assert!(!s.is_valid());
        s.wounds[0].face = None;
        s.traits.push(Trait {
            name: "  ".into(),
            negative: false,
        });
        assert!(!s.is_valid());
    }

    #[test]
    fn only_the_highest_checked_face_counts() {
        let mut s = BicorneSheet::default();
        assert_eq!(s.wound_face(), None);
        for w in s.wounds.iter_mut().filter(|w| w.kind == WoundKind::Light) {
            w.checked = w.face != Some(4);
        }
        assert_eq!(s.wound_face(), Some(3));
        s.wounds[0].checked = true;
        assert_eq!(s.wound_face(), Some(3), "scratches carry no face");
    }
}
