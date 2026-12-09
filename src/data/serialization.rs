use super::world_file::WorldSnapshot;

/// Serializa um `WorldSnapshot` em formato RON legível.
pub fn to_ron_string(snapshot: &WorldSnapshot) -> Result<String, ron::Error> {
    ron::ser::to_string_pretty(snapshot, ron::ser::PrettyConfig::default())
}

/// Desserializa um `WorldSnapshot` a partir de texto RON.
pub fn from_ron_string(source: &str) -> Result<WorldSnapshot, ron::error::SpannedError> {
    ron::from_str(source)
}
