use std::fs;
use std::path::Path;

use moxcms::{ColorProfile, DataColorSpace, ProfileClass, ProfileText};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrintProfile {
    pub name: String,
    pub data: Vec<u8>,
}

impl PrintProfile {
    #[must_use]
    pub fn read(path: &Path) -> Option<Self> {
        let data = fs::read(path).ok()?;
        let profile = ColorProfile::new_from_slice(&data).ok()?;
        if profile.profile_class != ProfileClass::OutputDevice
            || profile.color_space != DataColorSpace::Cmyk
        {
            return None;
        }
        let name = profile
            .description
            .and_then(own_name)
            .or_else(|| Some(path.file_stem()?.to_string_lossy().into_owned()))?;
        Some(Self { name, data })
    }
}

fn own_name(description: ProfileText) -> Option<String> {
    let name = match description {
        ProfileText::PlainString(text) => text,
        ProfileText::Localizable(texts) => texts.into_iter().next()?.value,
        ProfileText::Description(text) => text.ascii_string,
    };
    let name = name.trim_matches(|character: char| character == '\0' || character.is_whitespace());
    (!name.is_empty()).then(|| name.to_owned())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    const HEADER: usize = 128;

    pub(crate) fn profile(class: [u8; 4], space: [u8; 4], name: &str) -> Vec<u8> {
        let number = |number: usize| u32::try_from(number).unwrap().to_be_bytes();
        let mut description = b"desc\0\0\0\0".to_vec();
        description.extend(number(name.len() + 1));
        description.extend(name.as_bytes());
        description.extend([0; 79]);
        let start = HEADER + 4 + 12;
        let mut data = vec![0; HEADER];
        data[..4].copy_from_slice(&number(start + description.len()));
        data[8..12].copy_from_slice(&[2, 0x40, 0, 0]);
        data[12..16].copy_from_slice(&class);
        data[16..20].copy_from_slice(&space);
        data[20..24].copy_from_slice(b"Lab ");
        data[36..40].copy_from_slice(b"acsp");
        data.extend(number(1));
        data.extend(b"desc");
        data.extend(number(start));
        data.extend(number(description.len()));
        data.extend(description);
        data
    }

    fn read(data: &[u8]) -> Option<PrintProfile> {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("coated.icc");
        fs::write(&path, data).unwrap();
        PrintProfile::read(&path)
    }

    #[test]
    fn a_profile_of_a_printer_has_its_own_name() {
        let data = profile(*b"prtr", *b"CMYK", "Test Coated");

        let read = read(&data).unwrap();

        assert_eq!(read.name, "Test Coated");
        assert_eq!(read.data, data);
    }

    #[test]
    fn a_profile_without_a_name_gets_the_name_of_its_file() {
        let read = read(&profile(*b"prtr", *b"CMYK", "")).unwrap();

        assert_eq!(read.name, "coated");
    }

    #[test]
    fn only_a_cmyk_profile_of_a_printer_is_correct() {
        assert_eq!(read(&profile(*b"mntr", *b"CMYK", "Screen")), None);
        assert_eq!(read(&profile(*b"prtr", *b"RGB ", "Photo printer")), None);
        assert_eq!(read(b"text"), None);
        assert_eq!(PrintProfile::read(Path::new("missing.icc")), None);
    }
}
