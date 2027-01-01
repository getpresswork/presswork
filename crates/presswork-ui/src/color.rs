pub use iced::Color;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Colors {
    pub page: Color,
    /// The panels beside the text.
    pub panel: Color,
    pub chrome: Color,
    pub raised: Color,
    pub hover: Color,
    pub rule: Color,
    pub rule_strong: Color,
    pub ink: Color,
    pub ink_muted: Color,
    pub ink_faint: Color,
    pub placeholder: Color,
    pub accent: Color,
    pub accent_strong: Color,
    pub accent_soft: Color,
    pub accent_line: Color,
    pub accent_fill: Color,
    pub on_accent: Color,
    pub danger: Color,
    pub warning: Color,
    pub success: Color,
    pub info: Color,
    pub close: Color,
    pub on_close: Color,
    pub guide: Color,
    pub people: [Color; 8],
    pub editor: EditorColors,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EditorColors {
    pub current_line: Color,
    pub selection: Color,
    pub find_match: Color,
    pub ticket: Color,
    pub line_number: Color,
    pub comment: Color,
    pub keyword: Color,
    pub function: Color,
    pub string: Color,
    pub number: Color,
    pub heading: Color,
    pub operator: Color,
    pub reference: Color,
    pub error: Color,
}

pub const ISLANDS_LIGHT: Colors = Colors {
    page: rgb(0xFF, 0xFF, 0xFF),
    panel: rgb(0xF7, 0xF8, 0xFA),
    chrome: rgb(0xE9, 0xEA, 0xEE),
    raised: rgb(0xFF, 0xFF, 0xFF),
    hover: rgb(0xDD, 0xDF, 0xE4),
    rule: rgb(0xD1, 0xD3, 0xD9),
    rule_strong: rgb(0xC3, 0xC5, 0xCB),
    ink: rgb(0x00, 0x00, 0x00),
    ink_muted: rgb(0x5F, 0x62, 0x69),
    ink_faint: rgb(0x9F, 0xA2, 0xA8),
    placeholder: rgb(0x5F, 0x62, 0x69),
    accent: rgb(0x2F, 0x5E, 0xB9),
    accent_strong: rgb(0x2F, 0x5E, 0xB9),
    accent_soft: rgb(0xE3, 0xEB, 0xFE),
    accent_line: rgb(0xA7, 0xC5, 0xFF),
    accent_fill: rgb(0x38, 0x71, 0xE1),
    on_accent: rgb(0xFF, 0xFF, 0xFF),
    danger: rgb(0xA4, 0x41, 0x4A),
    warning: rgb(0x87, 0x58, 0x17),
    success: rgb(0x2A, 0x6E, 0x47),
    info: rgb(0x2A, 0x6C, 0x67),
    close: rgb(0xC4, 0x2B, 0x1C),
    on_close: rgb(0xFF, 0xFF, 0xFF),
    guide: rgb(0xD6, 0x24, 0x9F),
    people: [
        rgb(0x2F, 0x5E, 0xB9),
        rgb(0x2A, 0x6C, 0x67),
        rgb(0x6C, 0x4E, 0xBB),
        rgb(0x96, 0x4E, 0x37),
        rgb(0x2A, 0x6E, 0x47),
        rgb(0x87, 0x10, 0x94),
        rgb(0x65, 0x50, 0x00),
        rgb(0x8B, 0x27, 0x52),
    ],
    editor: EditorColors {
        current_line: rgb(0xF5, 0xF8, 0xFE),
        selection: rgb(0xD0, 0xDF, 0xFE),
        find_match: rgb(0xFD, 0xE7, 0xC9),
        ticket: rgb(0xE1, 0xEE, 0xEC),
        line_number: rgb(0x73, 0x76, 0x7C),
        comment: rgb(0x5F, 0x62, 0x69),
        keyword: rgb(0x00, 0x33, 0xB3),
        function: rgb(0x00, 0x62, 0x7A),
        string: rgb(0x2A, 0x6E, 0x47),
        number: rgb(0x17, 0x50, 0xEB),
        heading: rgb(0x2F, 0x5E, 0xB9),
        operator: rgb(0x4C, 0x4F, 0x56),
        reference: rgb(0x87, 0x10, 0x94),
        error: rgb(0xA4, 0x41, 0x4A),
    },
};

pub const ISLANDS_DARK: Colors = Colors {
    page: rgb(0x19, 0x1A, 0x1C),
    panel: rgb(0x21, 0x23, 0x27),
    chrome: rgb(0x26, 0x28, 0x2C),
    raised: rgb(0x33, 0x35, 0x3B),
    hover: rgb(0x40, 0x43, 0x4A),
    rule: rgb(0x40, 0x43, 0x4A),
    rule_strong: rgb(0x4C, 0x4F, 0x56),
    ink: rgb(0xD1, 0xD3, 0xD9),
    ink_muted: rgb(0x9F, 0xA2, 0xA8),
    ink_faint: rgb(0x73, 0x76, 0x7C),
    placeholder: rgb(0x9F, 0xA2, 0xA8),
    accent: rgb(0x71, 0xA1, 0xFE),
    accent_strong: rgb(0x2F, 0x5E, 0xB9),
    accent_soft: rgb(0x23, 0x35, 0x58),
    accent_line: rgb(0x2E, 0x4D, 0x89),
    accent_fill: rgb(0x38, 0x71, 0xE1),
    on_accent: rgb(0xFF, 0xFF, 0xFF),
    danger: rgb(0xF5, 0x7E, 0x84),
    warning: rgb(0xD5, 0x96, 0x37),
    success: rgb(0x6D, 0xB0, 0x83),
    info: rgb(0x6A, 0xAE, 0xA6),
    close: rgb(0xC4, 0x2B, 0x1C),
    on_close: rgb(0xFF, 0xFF, 0xFF),
    guide: rgb(0xD6, 0x24, 0x9F),
    people: [
        rgb(0x92, 0xB7, 0xFF),
        rgb(0x8C, 0xC1, 0xBA),
        rgb(0xBB, 0xAC, 0xF9),
        rgb(0xEE, 0xA5, 0x8E),
        rgb(0x8E, 0xC3, 0x9D),
        rgb(0xFF, 0x9B, 0x9F),
        rgb(0xE0, 0xC8, 0x50),
        rgb(0xE0, 0x83, 0xC7),
    ],
    editor: EditorColors {
        current_line: rgb(0x1F, 0x20, 0x24),
        selection: rgb(0x1E, 0x2E, 0x4C),
        find_match: rgb(0x32, 0x25, 0x17),
        ticket: rgb(0x18, 0x2B, 0x2A),
        line_number: rgb(0x8B, 0x8E, 0x94),
        comment: rgb(0x9F, 0xA2, 0xA8),
        keyword: rgb(0xCF, 0x8E, 0x6D),
        function: rgb(0x56, 0xA8, 0xF5),
        string: rgb(0x6A, 0xAB, 0x73),
        number: rgb(0x2A, 0xAC, 0xB8),
        heading: rgb(0x71, 0xA1, 0xFE),
        operator: rgb(0xBC, 0xBE, 0xC4),
        reference: rgb(0xC7, 0x7D, 0xBB),
        error: rgb(0xF5, 0x7E, 0x84),
    },
};

pub const ADWAITA_LIGHT: Colors = Colors {
    page: rgb(0xFF, 0xFF, 0xFF),
    panel: rgb(0xF6, 0xF6, 0xF8),
    chrome: rgb(0xEB, 0xEB, 0xED),
    raised: rgb(0xFF, 0xFF, 0xFF),
    hover: rgb(0xDE, 0xDD, 0xDA),
    rule: rgb(0xD5, 0xD5, 0xD8),
    rule_strong: rgb(0xC0, 0xBF, 0xBC),
    ink: rgb(0x33, 0x33, 0x38),
    ink_muted: rgb(0x5E, 0x5C, 0x64),
    ink_faint: rgb(0x9A, 0x99, 0x96),
    placeholder: rgb(0x5E, 0x5C, 0x64),
    accent: rgb(0x1A, 0x5F, 0xB4),
    accent_strong: rgb(0x1A, 0x5F, 0xB4),
    accent_soft: rgb(0xD3, 0xE3, 0xF8),
    accent_line: rgb(0x99, 0xC1, 0xF1),
    accent_fill: rgb(0x1C, 0x71, 0xD8),
    on_accent: rgb(0xFF, 0xFF, 0xFF),
    danger: rgb(0xA5, 0x1D, 0x2D),
    warning: rgb(0x63, 0x45, 0x2C),
    success: rgb(0x18, 0x70, 0x4A),
    info: rgb(0x81, 0x3D, 0x9C),
    close: rgb(0xC4, 0x2B, 0x1C),
    on_close: rgb(0xFF, 0xFF, 0xFF),
    guide: rgb(0xD6, 0x24, 0x9F),
    people: [
        rgb(0x1A, 0x5F, 0xB4),
        rgb(0x0F, 0x6B, 0x6B),
        rgb(0x61, 0x35, 0x83),
        rgb(0x9A, 0x4A, 0x00),
        rgb(0x18, 0x70, 0x4A),
        rgb(0xA5, 0x1D, 0x2D),
        rgb(0x5D, 0x4D, 0x0F),
        rgb(0x97, 0x47, 0x8E),
    ],
    editor: EditorColors {
        current_line: rgb(0xF3, 0xF3, 0xF5),
        selection: rgb(0xD3, 0xE3, 0xF8),
        find_match: rgb(0xFB, 0xF3, 0xB5),
        ticket: rgb(0xDF, 0xF3, 0xE6),
        line_number: rgb(0x5E, 0x5C, 0x64),
        comment: rgb(0x5E, 0x5C, 0x64),
        keyword: rgb(0xA5, 0x1D, 0x2D),
        function: rgb(0x1A, 0x5F, 0xB4),
        string: rgb(0x18, 0x70, 0x4A),
        number: rgb(0x81, 0x3D, 0x9C),
        heading: rgb(0x0F, 0x6B, 0x6B),
        operator: rgb(0x3D, 0x38, 0x46),
        reference: rgb(0x61, 0x35, 0x83),
        error: rgb(0xA5, 0x1D, 0x2D),
    },
};

pub const ADWAITA_DARK: Colors = Colors {
    page: rgb(0x22, 0x22, 0x26),
    panel: rgb(0x2E, 0x2E, 0x32),
    chrome: rgb(0x17, 0x17, 0x1A),
    raised: rgb(0x3A, 0x3A, 0x3F),
    hover: rgb(0x46, 0x46, 0x4C),
    rule: rgb(0x43, 0x43, 0x49),
    rule_strong: rgb(0x5F, 0x5F, 0x67),
    ink: rgb(0xDE, 0xDE, 0xE2),
    ink_muted: rgb(0xA9, 0xA9, 0xB0),
    ink_faint: rgb(0x7C, 0x7C, 0x84),
    placeholder: rgb(0xA9, 0xA9, 0xB0),
    accent: rgb(0x83, 0xB6, 0xF0),
    accent_strong: rgb(0x1A, 0x5F, 0xB4),
    accent_soft: rgb(0x26, 0x40, 0x5F),
    accent_line: rgb(0x2A, 0x6B, 0xB8),
    accent_fill: rgb(0x1C, 0x71, 0xD8),
    on_accent: rgb(0xFF, 0xFF, 0xFF),
    danger: rgb(0xFF, 0x93, 0x8C),
    warning: rgb(0xEF, 0xC0, 0x4B),
    success: rgb(0x78, 0xD4, 0x9B),
    info: rgb(0xD5, 0x9B, 0xDB),
    close: rgb(0xC4, 0x2B, 0x1C),
    on_close: rgb(0xFF, 0xFF, 0xFF),
    guide: rgb(0xD6, 0x24, 0x9F),
    people: [
        rgb(0x99, 0xC1, 0xF1),
        rgb(0x6F, 0xCF, 0xC8),
        rgb(0xDC, 0x8A, 0xDD),
        rgb(0xFF, 0xBE, 0x6F),
        rgb(0x8F, 0xF0, 0xA4),
        rgb(0xF9, 0xF0, 0x6B),
        rgb(0xFC, 0x98, 0x9B),
        rgb(0xDF, 0xD0, 0xFA),
    ],
    editor: EditorColors {
        current_line: rgb(0x2A, 0x2A, 0x2F),
        selection: rgb(0x26, 0x43, 0x6A),
        find_match: rgb(0x46, 0x3E, 0x18),
        ticket: rgb(0x1F, 0x3A, 0x2C),
        line_number: rgb(0x90, 0x90, 0x98),
        comment: rgb(0xAE, 0xB3, 0xBD),
        keyword: rgb(0xF4, 0xA9, 0x66),
        function: rgb(0x8F, 0xBD, 0xF2),
        string: rgb(0x93, 0xD6, 0xA2),
        number: rgb(0xD9, 0xA3, 0xDE),
        heading: rgb(0x7F, 0xD3, 0xCC),
        operator: rgb(0xB9, 0xB9, 0xC0),
        reference: rgb(0xE8, 0xD5, 0x79),
        error: rgb(0xFF, 0x93, 0x8C),
    },
};

pub const CYANOTYPE_LIGHT: Colors = Colors {
    page: rgb(0xF7, 0xFB, 0xFC),
    panel: rgb(0xEB, 0xF3, 0xF6),
    chrome: rgb(0xDA, 0xE7, 0xEE),
    raised: rgb(0xFF, 0xFF, 0xFF),
    hover: rgb(0xCF, 0xDE, 0xE6),
    rule: rgb(0xC1, 0xD3, 0xDC),
    rule_strong: rgb(0xAF, 0xC3, 0xCE),
    ink: rgb(0x0C, 0x20, 0x31),
    ink_muted: rgb(0x46, 0x5C, 0x6E),
    ink_faint: rgb(0x8C, 0xA2, 0xB1),
    placeholder: rgb(0x50, 0x66, 0x77),
    accent: rgb(0x14, 0x51, 0x7B),
    accent_strong: rgb(0x0E, 0x40, 0x65),
    accent_soft: rgb(0xBD, 0xD9, 0xEE),
    accent_line: rgb(0x77, 0xA9, 0xD0),
    accent_fill: rgb(0x15, 0x56, 0x80),
    on_accent: rgb(0xFF, 0xFF, 0xFF),
    danger: rgb(0x9E, 0x2B, 0x32),
    warning: rgb(0x76, 0x51, 0x12),
    success: rgb(0x33, 0x64, 0x31),
    info: rgb(0x02, 0x61, 0x68),
    close: rgb(0xC4, 0x2B, 0x1C),
    on_close: rgb(0xFF, 0xFF, 0xFF),
    guide: rgb(0xD6, 0x24, 0x9F),
    people: [
        rgb(0x0F, 0x62, 0x5D),
        rgb(0x5E, 0x41, 0x93),
        rgb(0x84, 0x3E, 0x21),
        rgb(0x35, 0x62, 0x2B),
        rgb(0x8A, 0x33, 0x62),
        rgb(0x70, 0x57, 0x0F),
        rgb(0x15, 0x66, 0xB1),
        rgb(0x87, 0x45, 0x95),
    ],
    editor: EditorColors {
        current_line: rgb(0xEB, 0xF5, 0xFA),
        selection: rgb(0xBF, 0xDA, 0xF0),
        find_match: rgb(0xF5, 0xEB, 0xB9),
        ticket: rgb(0xCC, 0xEF, 0xE5),
        line_number: rgb(0x60, 0x75, 0x84),
        comment: rgb(0x48, 0x60, 0x71),
        keyword: rgb(0x0E, 0x4F, 0x86),
        function: rgb(0x03, 0x5E, 0x64),
        string: rgb(0x47, 0x5B, 0x22),
        number: rgb(0x74, 0x41, 0x7C),
        heading: rgb(0x14, 0x51, 0x7B),
        operator: rgb(0x34, 0x4A, 0x5D),
        reference: rgb(0x7E, 0x44, 0x23),
        error: rgb(0x9E, 0x2B, 0x32),
    },
};

pub const CYANOTYPE_DARK: Colors = Colors {
    page: rgb(0x0E, 0x26, 0x3A),
    panel: rgb(0x12, 0x2C, 0x40),
    chrome: rgb(0x19, 0x34, 0x49),
    raised: rgb(0x22, 0x3F, 0x56),
    hover: rgb(0x2A, 0x4A, 0x62),
    rule: rgb(0x31, 0x52, 0x6B),
    rule_strong: rgb(0x3A, 0x5D, 0x78),
    ink: rgb(0xD9, 0xE4, 0xE5),
    ink_muted: rgb(0x9F, 0xB7, 0xC1),
    ink_faint: rgb(0x62, 0x7F, 0x92),
    placeholder: rgb(0x98, 0xB1, 0xBC),
    accent: rgb(0x8D, 0xCD, 0xE8),
    accent_strong: rgb(0xBE, 0xDE, 0xE5),
    accent_soft: rgb(0x1B, 0x4E, 0x72),
    accent_line: rgb(0x37, 0x79, 0xA1),
    accent_fill: rgb(0x9F, 0xCB, 0xD9),
    on_accent: rgb(0x07, 0x22, 0x38),
    danger: rgb(0xFB, 0x90, 0x8A),
    warning: rgb(0xE5, 0xBE, 0x72),
    success: rgb(0x95, 0xD8, 0x99),
    info: rgb(0x7C, 0xD3, 0xCB),
    close: rgb(0xC4, 0x2B, 0x1C),
    on_close: rgb(0xFF, 0xFF, 0xFF),
    guide: rgb(0xD6, 0x24, 0x9F),
    people: [
        rgb(0x81, 0xD6, 0xCA),
        rgb(0xC2, 0xAD, 0xF3),
        rgb(0xF4, 0xA4, 0x85),
        rgb(0x9B, 0xD6, 0x94),
        rgb(0xEE, 0x9F, 0xC4),
        rgb(0xE2, 0xC9, 0x7D),
        rgb(0x5C, 0xBA, 0xFC),
        rgb(0xFE, 0xB2, 0xFD),
    ],
    editor: EditorColors {
        current_line: rgb(0x15, 0x2E, 0x43),
        selection: rgb(0x12, 0x41, 0x65),
        find_match: rgb(0x45, 0x3E, 0x1D),
        ticket: rgb(0x0F, 0x44, 0x3F),
        line_number: rgb(0x78, 0x95, 0xA7),
        comment: rgb(0x95, 0xB0, 0xBB),
        keyword: rgb(0xDF, 0xCB, 0x90),
        function: rgb(0x8E, 0xD4, 0xE8),
        string: rgb(0xA2, 0xD6, 0xAF),
        number: rgb(0xCF, 0xAF, 0xE7),
        heading: rgb(0x8D, 0xCD, 0xE8),
        operator: rgb(0xAD, 0xC2, 0xCA),
        reference: rgb(0xEC, 0xAE, 0x8E),
        error: rgb(0xFB, 0x90, 0x8A),
    },
};

pub const CONTRAST_LIGHT: Colors = Colors {
    page: rgb(0xFF, 0xFF, 0xFF),
    panel: rgb(0xFF, 0xFF, 0xFF),
    chrome: rgb(0xD9, 0xD9, 0xD9),
    raised: rgb(0xFF, 0xFF, 0xFF),
    hover: rgb(0xD0, 0xD0, 0xD0),
    rule: rgb(0x6E, 0x6E, 0x6E),
    rule_strong: rgb(0x00, 0x00, 0x00),
    ink: rgb(0x00, 0x00, 0x00),
    ink_muted: rgb(0x2B, 0x2B, 0x2B),
    ink_faint: rgb(0x6B, 0x6B, 0x6B),
    placeholder: rgb(0x57, 0x57, 0x57),
    accent: rgb(0x00, 0x37, 0x8F),
    accent_strong: rgb(0x00, 0x2A, 0x6E),
    accent_soft: rgb(0xD6, 0xE4, 0xFF),
    accent_line: rgb(0x00, 0x37, 0x8F),
    accent_fill: rgb(0x00, 0x3E, 0x9C),
    on_accent: rgb(0xFF, 0xFF, 0xFF),
    danger: rgb(0x7A, 0x00, 0x00),
    warning: rgb(0x57, 0x38, 0x00),
    success: rgb(0x00, 0x48, 0x1D),
    info: rgb(0x00, 0x46, 0x50),
    close: rgb(0xA3, 0x1A, 0x0E),
    on_close: rgb(0xFF, 0xFF, 0xFF),
    guide: rgb(0xD6, 0x24, 0x9F),
    people: [
        rgb(0x00, 0x37, 0x8F),
        rgb(0x00, 0x46, 0x50),
        rgb(0x4A, 0x1D, 0x96),
        rgb(0x6B, 0x28, 0x00),
        rgb(0x00, 0x48, 0x1D),
        rgb(0x6E, 0x00, 0x66),
        rgb(0x4C, 0x40, 0x00),
        rgb(0x7A, 0x16, 0x36),
    ],
    editor: EditorColors {
        current_line: rgb(0xEE, 0xEE, 0xEE),
        selection: rgb(0xBD, 0xD7, 0xFF),
        find_match: rgb(0xFF, 0xE0, 0x8A),
        ticket: rgb(0xC9, 0xF0, 0xE0),
        line_number: rgb(0x3A, 0x3A, 0x3A),
        comment: rgb(0x33, 0x33, 0x33),
        keyword: rgb(0x00, 0x23, 0x8A),
        function: rgb(0x00, 0x46, 0x50),
        string: rgb(0x00, 0x48, 0x1D),
        number: rgb(0x4A, 0x1D, 0x96),
        heading: rgb(0x00, 0x00, 0x00),
        operator: rgb(0x1F, 0x1F, 0x1F),
        reference: rgb(0x6E, 0x00, 0x66),
        error: rgb(0x7A, 0x00, 0x00),
    },
};

pub const CONTRAST_DARK: Colors = Colors {
    page: rgb(0x00, 0x00, 0x00),
    panel: rgb(0x00, 0x00, 0x00),
    chrome: rgb(0x2A, 0x2A, 0x2A),
    raised: rgb(0x16, 0x16, 0x16),
    hover: rgb(0x3D, 0x3D, 0x3D),
    rule: rgb(0x8C, 0x8C, 0x8C),
    rule_strong: rgb(0xFF, 0xFF, 0xFF),
    ink: rgb(0xFF, 0xFF, 0xFF),
    ink_muted: rgb(0xE0, 0xE0, 0xE0),
    ink_faint: rgb(0x9E, 0x9E, 0x9E),
    placeholder: rgb(0xA3, 0xA3, 0xA3),
    accent: rgb(0xA8, 0xCC, 0xFF),
    accent_strong: rgb(0x0A, 0x45, 0x9C),
    accent_soft: rgb(0x12, 0x2C, 0x55),
    accent_line: rgb(0xA8, 0xCC, 0xFF),
    accent_fill: rgb(0x0B, 0x4F, 0xB3),
    on_accent: rgb(0xFF, 0xFF, 0xFF),
    danger: rgb(0xFF, 0xB8, 0xB8),
    warning: rgb(0xFF, 0xD1, 0x66),
    success: rgb(0x8D, 0xF0, 0xAE),
    info: rgb(0x8F, 0xE3, 0xEE),
    close: rgb(0xA3, 0x1A, 0x0E),
    on_close: rgb(0xFF, 0xFF, 0xFF),
    guide: rgb(0xD6, 0x24, 0x9F),
    people: [
        rgb(0xA8, 0xCC, 0xFF),
        rgb(0x8F, 0xE3, 0xEE),
        rgb(0xDC, 0xC8, 0xFF),
        rgb(0xFF, 0xC5, 0x9E),
        rgb(0x8D, 0xF0, 0xAE),
        rgb(0xFF, 0xB8, 0xDC),
        rgb(0xCB, 0xC8, 0x51),
        rgb(0xE8, 0xA3, 0xFB),
    ],
    editor: EditorColors {
        current_line: rgb(0x1A, 0x1A, 0x1A),
        selection: rgb(0x12, 0x2C, 0x55),
        find_match: rgb(0x33, 0x27, 0x00),
        ticket: rgb(0x0F, 0x33, 0x29),
        line_number: rgb(0xC4, 0xC4, 0xC4),
        comment: rgb(0xD6, 0xD6, 0xD6),
        keyword: rgb(0xFF, 0xBF, 0x9C),
        function: rgb(0xA8, 0xCC, 0xFF),
        string: rgb(0x8D, 0xF0, 0xAE),
        number: rgb(0x8F, 0xE3, 0xEE),
        heading: rgb(0xFF, 0xFF, 0xFF),
        operator: rgb(0xF0, 0xF0, 0xF0),
        reference: rgb(0xF3, 0xBF, 0xFF),
        error: rgb(0xFF, 0xB8, 0xB8),
    },
};

pub const LIGHT: Colors = ISLANDS_LIGHT;
pub const DARK: Colors = ISLANDS_DARK;

#[must_use]
pub const fn rgb(red: u8, green: u8, blue: u8) -> Color {
    Color {
        r: channel(red),
        g: channel(green),
        b: channel(blue),
        a: 1.0,
    }
}

const fn channel(value: u8) -> f32 {
    value as f32 / 255.0
}

#[must_use]
pub fn mix(from: Color, to: Color, amount: f32) -> Color {
    let blend = |a: f32, b: f32| a + (b - a) * amount;
    Color {
        r: blend(from.r, to.r),
        g: blend(from.g, to.g),
        b: blend(from.b, to.b),
        a: blend(from.a, to.a),
    }
}

#[must_use]
pub fn contrast(foreground: Color, background: Color) -> f32 {
    let (lighter, darker) = {
        let a = luminance(foreground);
        let b = luminance(background);
        if a > b { (a, b) } else { (b, a) }
    };
    (lighter + 0.05) / (darker + 0.05)
}

fn luminance(color: Color) -> f32 {
    let linear = |value: f32| {
        if value <= 0.040_45 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(color.r) + 0.7152 * linear(color.g) + 0.0722 * linear(color.b)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    const TEXT_MINIMUM: f32 = 4.5;
    const HIGH_MINIMUM: f32 = 7.0;
    const HIGH: &str = "High contrast";

    const SCHEMES: [(&str, &Colors); 8] = [
        ("High contrast Light", &CONTRAST_LIGHT),
        ("High contrast Dark", &CONTRAST_DARK),
        ("Islands Light", &ISLANDS_LIGHT),
        ("Islands Dark", &ISLANDS_DARK),
        ("Adwaita Light", &ADWAITA_LIGHT),
        ("Adwaita Dark", &ADWAITA_DARK),
        ("Cyanotype Light", &CYANOTYPE_LIGHT),
        ("Cyanotype Dark", &CYANOTYPE_DARK),
    ];

    pub(crate) fn assert_readable(name: &str, foreground: Color, background: Color) {
        let ratio = contrast(foreground, background);
        let minimum = if name.starts_with(HIGH) {
            HIGH_MINIMUM
        } else {
            TEXT_MINIMUM
        };
        assert!(
            ratio >= minimum,
            "{name}: contrast {ratio:.2} is below {minimum}"
        );
    }

    #[test]
    fn rgb_makes_an_opaque_color() {
        let color = rgb(0xFF, 0x80, 0x00);

        assert!((color.r - 1.0).abs() < f32::EPSILON);
        assert!((color.g - 128.0 / 255.0).abs() < f32::EPSILON);
        assert!(color.b.abs() < f32::EPSILON);
        assert!((color.a - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn contrast_of_black_on_white_is_twenty_one() {
        let ratio = contrast(rgb(0x00, 0x00, 0x00), rgb(0xFF, 0xFF, 0xFF));

        assert!((ratio - 21.0).abs() < 0.01);
    }

    #[test]
    fn mix_moves_between_two_colors() {
        let middle = mix(rgb(0x00, 0x00, 0x00), rgb(0xFF, 0xFF, 0xFF), 0.5);

        assert!((middle.r - 0.5).abs() < 0.01);
    }

    #[test]
    fn the_lines_of_the_high_contrast_schemes_stand_out() {
        for colors in [CONTRAST_LIGHT, CONTRAST_DARK] {
            for surface in [colors.page, colors.chrome, colors.raised] {
                for line in [colors.rule, colors.rule_strong] {
                    assert!(contrast(line, surface) >= 3.0, "{line:?} on {surface:?}");
                }
            }
        }
    }

    #[test]
    fn an_example_in_a_field_is_readable_and_differs_from_a_value() {
        for (theme, colors) in SCHEMES {
            assert_readable(
                &format!("{theme} example"),
                colors.placeholder,
                colors.raised,
            );
            let ratio = contrast(colors.ink, colors.placeholder);
            let minimum = if theme.starts_with(HIGH) { 2.5 } else { 1.7 };
            assert!(ratio >= minimum, "{theme}: {ratio:.2}");
        }
    }

    #[test]
    fn the_guide_color_stands_out_on_white_paper() {
        for (_, colors) in SCHEMES {
            assert!(contrast(colors.guide, rgb(0xFF, 0xFF, 0xFF)) >= 3.0);
        }
    }

    #[test]
    fn the_colors_of_people_are_readable_on_the_page_and_the_chrome_and_differ() {
        for (theme, colors) in SCHEMES {
            for (index, person) in colors.people.iter().enumerate() {
                for (surface, background) in [("page", colors.page), ("chrome", colors.chrome)] {
                    assert_readable(
                        &format!("{theme} person {index} on {surface}"),
                        *person,
                        background,
                    );
                }
                assert_readable(
                    &format!("{theme} letters of book {index}"),
                    *person,
                    mix(colors.page, *person, 0.14),
                );
                assert!(
                    colors.people[..index].iter().all(|other| other != person),
                    "{theme} person {index} has the color of another person"
                );
            }
        }
    }

    #[test]
    fn editor_text_colors_are_readable_on_all_editor_backgrounds() {
        for (theme, colors) in SCHEMES {
            let editor = colors.editor;
            for (surface, background) in [
                ("page", colors.page),
                ("current line", editor.current_line),
                ("selection", editor.selection),
                ("find match", editor.find_match),
                ("ticket", editor.ticket),
            ] {
                for (role, foreground) in [
                    ("ink", colors.ink),
                    ("comment", editor.comment),
                    ("keyword", editor.keyword),
                    ("function", editor.function),
                    ("string", editor.string),
                    ("number", editor.number),
                    ("heading", editor.heading),
                    ("operator", editor.operator),
                    ("reference", editor.reference),
                    ("error", editor.error),
                ] {
                    assert_readable(
                        &format!("{theme} {role} on {surface}"),
                        foreground,
                        background,
                    );
                }
            }
            assert_readable(
                &format!("{theme} line number on page"),
                editor.line_number,
                colors.page,
            );
        }
    }

    #[test]
    fn all_text_colors_are_readable_on_all_surfaces() {
        for (theme, colors) in SCHEMES {
            for (surface, background) in [
                ("page", colors.page),
                ("panel", colors.panel),
                ("chrome", colors.chrome),
                ("raised", colors.raised),
            ] {
                for (role, foreground) in [
                    ("ink", colors.ink),
                    ("ink_muted", colors.ink_muted),
                    ("accent", colors.accent),
                    ("danger", colors.danger),
                    ("warning", colors.warning),
                    ("success", colors.success),
                    ("info", colors.info),
                ] {
                    assert_readable(
                        &format!("{theme} {role} on {surface}"),
                        foreground,
                        background,
                    );
                }
            }
            assert_readable(
                &format!("{theme} on_accent on accent_fill"),
                colors.on_accent,
                colors.accent_fill,
            );
            assert_readable(
                &format!("{theme} on_accent on accent_strong"),
                colors.on_accent,
                colors.accent_strong,
            );
            assert_readable(
                &format!("{theme} accent on accent_soft"),
                colors.accent,
                colors.accent_soft,
            );
            assert_readable(
                &format!("{theme} ink on accent_soft"),
                colors.ink,
                colors.accent_soft,
            );
            assert_readable(
                &format!("{theme} on_close on close"),
                colors.on_close,
                colors.close,
            );
        }
    }
}
