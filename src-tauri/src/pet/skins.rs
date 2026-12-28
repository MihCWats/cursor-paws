//! The eleven characters (see skins.js).

use super::canvas::{hex, Rgba};

/// What kind of animal it is, which also decides its ears, its tail and its voice.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Species {
    Cat,
    Fox,
    Bunny,
    Dog,
    Bear,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pattern {
    Tabby,
    Solid,
    Tuxedo,
    Calico,
    Siamese,
    Fox,
    Spotted,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Accessory {
    None,
    Bowtie(Rgba),
    Bell(Rgba),
    Collar(Rgba),
    SantaHat,
}

pub struct Skin {
    pub id: &'static str,
    pub species: Species,
    pub pattern: Pattern,
    pub coat: Rgba,
    pub coat_dark: Rgba,
    pub coat_light: Rgba,
    pub belly: Rgba,
    pub paw_tip: Rgba,
    pub ear_inner: Rgba,
    pub stripe: Rgba,
    pub patch: Rgba,
    pub ring_eyes: bool, // a glowing ring round the pupil instead of one glossy button
    pub iris: Rgba,
    pub pupil: Option<Rgba>, // none where the iris is as dark
    pub nose: Option<Rgba>,
    pub accessory: Accessory,
}

const TABBY: Skin = Skin {
    id: "marmalade",
    species: Species::Cat,
    pattern: Pattern::Tabby,
    coat: hex(0xeb8224),
    coat_dark: hex(0xcf6914),
    coat_light: hex(0xf7a24e),
    belly: hex(0xfae5c8),
    paw_tip: hex(0xfae5c8),
    ear_inner: hex(0xf4a999),
    stripe: hex(0xb84e10),
    patch: hex(0x5a3d2b),
    ring_eyes: false,
    iris: hex(0x24160c),
    pupil: None,
    nose: Some(hex(0xe07b72)),
    accessory: Accessory::None,
};

const BLACK: Skin = Skin {
    id: "midnight",
    pattern: Pattern::Solid,
    coat: hex(0x18181c),
    coat_dark: hex(0x0e0e11),
    coat_light: hex(0x282830),
    belly: hex(0x1e1e24),
    paw_tip: hex(0x18181c),
    ear_inner: hex(0x2e242a),
    ring_eyes: true,
    iris: hex(0xf3c638),
    pupil: Some(hex(0x111114)),
    nose: None,
    ..TABBY
};

pub const SKINS: [Skin; 11] = [
    TABBY,
    BLACK,
    Skin {
        id: "tuxedo",
        pattern: Pattern::Tuxedo,
        coat: hex(0x1d1e24),
        coat_dark: hex(0x121318),
        coat_light: hex(0x2f313b),
        belly: hex(0xf8f7f3),
        paw_tip: hex(0xf8f7f3),
        ear_inner: hex(0xd89aa6),
        iris: hex(0x48b85a),
        pupil: Some(hex(0x121417)),
        nose: None,
        accessory: Accessory::Bowtie(hex(0xd93232)),
        ..TABBY
    },
    Skin {
        id: "calico",
        pattern: Pattern::Calico,
        coat: hex(0xf7f3eb),
        coat_dark: hex(0xe4ddd0),
        coat_light: hex(0xffffff),
        belly: hex(0xfdfbf7),
        paw_tip: hex(0xfcfaf5),
        ear_inner: hex(0xf2b0b2),
        stripe: hex(0xe57e25),
        patch: hex(0x5d3e2c),
        iris: hex(0x45a86b),
        pupil: Some(hex(0x141a15)),
        nose: Some(hex(0xe8959a)),
        ..TABBY
    },
    Skin {
        id: "siamese",
        pattern: Pattern::Siamese,
        coat: hex(0xede0cc),
        coat_dark: hex(0xdacab2),
        coat_light: hex(0xf8f0e3),
        belly: hex(0xf5ecdd),
        paw_tip: hex(0x4c382c),
        ear_inner: hex(0x785a4a),
        stripe: hex(0x4a3529),
        iris: hex(0x46a8f2),
        pupil: Some(hex(0x132238)),
        nose: Some(hex(0xc98f86)),
        ..TABBY
    },
    Skin {
        id: "smoke",
        coat: hex(0x8d929c),
        coat_dark: hex(0x737882),
        coat_light: hex(0xa6abb5),
        belly: hex(0xced2d9),
        paw_tip: hex(0xb6bbc4),
        ear_inner: hex(0xc8a8ae),
        stripe: hex(0x5b606a),
        ring_eyes: true,
        iris: hex(0xf3c638),
        pupil: Some(hex(0x1a1b1f)),
        nose: None,
        accessory: Accessory::Bell(hex(0xd9383a)),
        ..TABBY
    },
    Skin {
        id: "fox",
        species: Species::Fox,
        pattern: Pattern::Fox,
        coat: hex(0xe3641c),
        coat_dark: hex(0xbf4c10),
        coat_light: hex(0xf5843c),
        belly: hex(0xfaf7f2),
        paw_tip: hex(0x362319),
        ear_inner: hex(0xf6dec6),
        stripe: hex(0x362319),
        iris: hex(0x24150c),
        pupil: Some(hex(0x120a05)),
        nose: Some(hex(0x2a1b14)),
        ..TABBY
    },
    Skin {
        id: "bunny",
        species: Species::Bunny,
        pattern: Pattern::Solid,
        coat: hex(0xf8f3f1),
        coat_dark: hex(0xdfd1cc),
        coat_light: hex(0xffffff),
        belly: hex(0xffffff),
        paw_tip: hex(0xf5e8e6),
        ear_inner: hex(0xf4b6c2),
        iris: hex(0x231b1c),
        nose: Some(hex(0xf09aa8)),
        ..TABBY
    },
    Skin {
        id: "bear",
        species: Species::Bear,
        pattern: Pattern::Solid,
        coat: hex(0x7a4f30),
        coat_dark: hex(0x613c21),
        coat_light: hex(0x946542),
        belly: hex(0xcfa47c),
        paw_tip: hex(0x633d23),
        ear_inner: hex(0xb5845d),
        iris: hex(0x1e140d),
        nose: Some(hex(0x291a10)),
        ..TABBY
    },
    Skin {
        id: "puppy",
        species: Species::Dog,
        pattern: Pattern::Spotted,
        coat: hex(0xf7f2e8),
        coat_dark: hex(0xe5dccb),
        coat_light: hex(0xffffff),
        belly: hex(0xfdfbf6),
        paw_tip: hex(0xfaf6ee),
        ear_inner: hex(0x784829),
        stripe: hex(0x9b5c34),
        patch: hex(0x7a4524),
        iris: hex(0x291a10),
        nose: Some(hex(0x2b1b12)),
        accessory: Accessory::Collar(hex(0x367bf0)),
        ..TABBY
    },
    Skin { id: "santa", nose: Some(hex(0xd92d2d)), accessory: Accessory::SantaHat, ..BLACK },
];

pub fn skin(id: &str) -> &'static Skin {
    static ALL: [Skin; 11] = SKINS;
    ALL.iter().find(|s| s.id == id).unwrap_or(&ALL[0])
}

impl Skin {
    pub fn has_hat(&self) -> bool {
        self.accessory == Accessory::SantaHat
    }
    pub fn is_bear(&self) -> bool {
        self.species == Species::Bear
    }
}
