/// The Astryx colour schemes, each with a light and a dark palette.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemePreset {
    #[default]
    Neutral,
    Butter,
    Chocolate,
    Gothic,
    Matcha,
    Stone,
    Y2k,
}

impl ThemePreset {
    pub const ALL: [Self; 7] = [
        Self::Neutral,
        Self::Butter,
        Self::Chocolate,
        Self::Gothic,
        Self::Matcha,
        Self::Stone,
        Self::Y2k,
    ];

    /// The saved name of the preset.
    pub fn key(self) -> &'static str {
        match self {
            Self::Neutral => "neutral",
            Self::Butter => "butter",
            Self::Chocolate => "chocolate",
            Self::Gothic => "gothic",
            Self::Matcha => "matcha",
            Self::Stone => "stone",
            Self::Y2k => "y2k",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Neutral => "Neutral",
            Self::Butter => "Butter",
            Self::Chocolate => "Chocolate",
            Self::Gothic => "Gothic",
            Self::Matcha => "Matcha",
            Self::Stone => "Stone",
            Self::Y2k => "Y2K",
        }
    }

    /// The preset saved as `key`; names from older versions fall back to Neutral.
    pub fn from_key(key: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|preset| preset.key().eq_ignore_ascii_case(key.trim()))
            .unwrap_or_default()
    }

    /// Whether this preset keeps its dark palette in light mode too.
    pub fn always_dark(self) -> bool {
        self == Self::Gothic
    }
}
