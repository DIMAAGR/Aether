// Generated from AOSP android-15.0.0_r1 by tests/fixtures/system-server/audio_strategies.py.
// Copyright (C) The Android Open Source Project, Apache License 2.0.
use super::{Attribute, Strategy};

pub(super) const STRATEGIES: &[Strategy] = &[
    Strategy {
        id: 15,
        name: "STRATEGY_PHONE",
        attributes: &[
            Attribute {
                stream: 0,
                group: 14,
                content: 0,
                usage: 2,
                flags: 0,
                tag: "",
            },
            Attribute {
                stream: 6,
                group: 4,
                content: 0,
                usage: 0,
                flags: 4,
                tag: "",
            },
        ],
    },
    Strategy {
        id: 16,
        name: "STRATEGY_SONIFICATION",
        attributes: &[
            Attribute {
                stream: 2,
                group: 11,
                content: 0,
                usage: 6,
                flags: 0,
                tag: "",
            },
            Attribute {
                stream: 4,
                group: 2,
                content: 0,
                usage: 4,
                flags: 0,
                tag: "",
            },
        ],
    },
    Strategy {
        id: 17,
        name: "STRATEGY_ENFORCED_AUDIBLE",
        attributes: &[Attribute {
            stream: 7,
            group: 6,
            content: 0,
            usage: 0,
            flags: 1,
            tag: "",
        }],
    },
    Strategy {
        id: 18,
        name: "STRATEGY_ACCESSIBILITY",
        attributes: &[Attribute {
            stream: 10,
            group: 1,
            content: 0,
            usage: 11,
            flags: 0,
            tag: "",
        }],
    },
    Strategy {
        id: 19,
        name: "STRATEGY_SONIFICATION_RESPECTFUL",
        attributes: &[
            Attribute {
                stream: 5,
                group: 8,
                content: 0,
                usage: 5,
                flags: 0,
                tag: "",
            },
            Attribute {
                stream: 5,
                group: 8,
                content: 0,
                usage: 10,
                flags: 0,
                tag: "",
            },
        ],
    },
    Strategy {
        id: 20,
        name: "STRATEGY_MEDIA",
        attributes: &[
            Attribute {
                stream: 11,
                group: 3,
                content: 1,
                usage: 16,
                flags: 0,
                tag: "",
            },
            Attribute {
                stream: 3,
                group: 7,
                content: 0,
                usage: 1,
                flags: 0,
                tag: "",
            },
            Attribute {
                stream: 3,
                group: 7,
                content: 0,
                usage: 14,
                flags: 0,
                tag: "",
            },
            Attribute {
                stream: 3,
                group: 7,
                content: 0,
                usage: 16,
                flags: 0,
                tag: "",
            },
            Attribute {
                stream: 3,
                group: 7,
                content: 0,
                usage: 12,
                flags: 0,
                tag: "",
            },
            Attribute {
                stream: 3,
                group: 7,
                content: 0,
                usage: 0,
                flags: 0,
                tag: "",
            },
            Attribute {
                stream: 1,
                group: 12,
                content: 0,
                usage: 13,
                flags: 0,
                tag: "",
            },
        ],
    },
    Strategy {
        id: 21,
        name: "STRATEGY_DTMF",
        attributes: &[Attribute {
            stream: 8,
            group: 5,
            content: 0,
            usage: 3,
            flags: 0,
            tag: "",
        }],
    },
    Strategy {
        id: 22,
        name: "STRATEGY_CALL_ASSISTANT",
        attributes: &[Attribute {
            stream: 14,
            group: 23,
            content: 0,
            usage: 17,
            flags: 0,
            tag: "",
        }],
    },
    Strategy {
        id: 24,
        name: "STRATEGY_TRANSMITTED_THROUGH_SPEAKER",
        attributes: &[
            Attribute {
                stream: 9,
                group: 13,
                content: 0,
                usage: 0,
                flags: 8,
                tag: "",
            },
            Attribute {
                stream: 9,
                group: 13,
                content: 1997,
                usage: 0,
                flags: 0,
                tag: "",
            },
        ],
    },
    Strategy {
        id: 25,
        name: "STRATEGY_REROUTING",
        attributes: &[Attribute {
            stream: 12,
            group: 10,
            content: 0,
            usage: 15,
            flags: 0,
            tag: "reserved_internal_strategy",
        }],
    },
    Strategy {
        id: 26,
        name: "STRATEGY_PATCH",
        attributes: &[Attribute {
            stream: 13,
            group: 9,
            content: 0,
            usage: 0,
            flags: 0,
            tag: "reserved_internal_strategy",
        }],
    },
];

// (volume group, minimum, maximum) before initStreamVolume.
pub(super) const INITIAL_RANGES: &[(i32, i32, i32)] = &[
    (1, -1, -1),
    (2, -1, -1),
    (3, -1, -1),
    (4, -1, -1),
    (5, -1, -1),
    (6, -1, -1),
    (7, -1, -1),
    (8, -1, -1),
    (9, 0, 100),
    (10, 0, 100),
    (11, -1, -1),
    (12, -1, -1),
    (13, -1, -1),
    (14, -1, -1),
    (23, 0, 100),
];

pub(super) const CALL_SCREEN_SUPPORTED: bool = false;
