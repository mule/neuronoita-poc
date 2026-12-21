#[repr(u8)]
#[derive(Debug, Default, Copy, Clone, PartialEq, Eq)]
pub enum Material {
    #[default]
    Empty = 0,
    Alloy = 1,
    Regolith = 2,
    Coolant = 3,
    Plasma = 4,
    Acid = 5,
    Steam = 6,
}

#[derive(Debug, Default, Copy, Clone, PartialEq, Eq)]
pub struct Cell {
    pub material: Material,
    pub temperature: i16,
    pub life: u8,
    pub flags: u8,
    pub variation: u8,
    pub vx: i8,
    pub vy: i8,
}

impl Cell {
    pub fn new(material: Material) -> Self {
        Self {
            material,
            ..Self::default()
        }
    }
}

#[test]
fn layout_and_ids() {
    use Material::*;
    assert_eq!(size_of::<Cell>(), 8);
    assert_eq!(
        [Empty, Alloy, Regolith, Coolant, Plasma, Acid, Steam].map(|m| m as u8),
        [0, 1, 2, 3, 4, 5, 6]
    );
}
