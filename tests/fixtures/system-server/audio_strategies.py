"""Generate the immutable M05 strategy table from the android-15.0.0_r1 phone policy."""
from pathlib import Path
import hashlib
import re
import subprocess
import sys
import xml.etree.ElementTree as ET


def source(name, digest):
    data = (Path(sys.argv[1]) / name).read_bytes()
    if hashlib.sha256(data).hexdigest() != digest:
        raise ValueError(name)
    return data.decode()


# frameworks/av/services/audiopolicy/{engine/common/src,engine/config/include,config}
config = source("EngineDefaultConfig.h", "d5a9def032b5b19fbf3580bfa388c1e10defb9bcecdb916eae65e7f8585dfecf")
header = source("EngineConfig.h", "c94959367155c4325f026258f2baf583272f873f66a8717d6eeb680669d4e415")
volumes = source("audio_policy_volumes.xml", "6732440a6237e80159e71cd4b861d94b9aed6908070a43786f9e216bfbb3f2c7")
# system/media/audio/include/system
enums = source("audio-hal-enums.h", "4779709ebf23a2c7dcefb83fc8a48dbc8ff49fb61c7ee6c66a0921a05fde4420")
audio = source("audio.h", "fb568c511413ba80cf891d2eaf1c9bd58af76b086fad1ba0db8b9a222b389a26")
policy = source("audio_policy_configuration.xml", "4fe50b67e90f1baab8d4e8ecd59efded4bfd45b2acefe8171d1668b1cba1fae7")
defaults = source("AudioPolicyConfig.h", "d46d7d89ee88c4cfb46b55bf50136f70f688b268548034704d1eb4e860f90a43")
if ET.fromstring(policy).find("globalConfiguration").attrib != {"speaker_drc_enabled": "true"}:
    raise ValueError("review global policy overrides")
screen = re.search(r"bool mIsCallScreenModeSupported = (true|false);", defaults)[1]
values = dict(re.findall(r"V\((AUDIO_\w+), (\d+)\)", enums))
values.update(re.findall(r"(AUDIO_FLAG_\w+)\s*=\s*(0x[0-9a-fA-F]+)", audio))
tag = re.search(r'#define AUDIO_TAG_APM_RESERVED_INTERNAL "(\w+)"', header)[1]
# EngineConfig's ordered legacy groups and EngineBase::processParsingResult
# share the handle sequence with strategies. Missing groups allocate on first use.
groups = {name: i for i, name in enumerate(sorted({v.attrib["stream"] for v in ET.fromstring(volumes)}), 1)}
strategies = []
body = config.split("const engineConfig::VolumeGroups")[0]
for strategy in re.split(r'\{"STRATEGY_', body)[1:]:
    name = "STRATEGY_" + strategy.split('"')[0]
    sid = len(groups) + len(strategies) + 1
    attrs = []
    for group in re.split(r'\{AUDIO_STREAM_', strategy)[1:]:
        stream = "AUDIO_STREAM_" + group.split(",")[0]
        if stream not in groups:
            groups[stream] = sid + 1
        for content, usage, flag, tags in re.findall(
                r'\{(AUDIO_CONTENT_TYPE_\w+),\s*(AUDIO_USAGE_\w+),\s*AUDIO_SOURCE_DEFAULT,\s*'
                r'(AUDIO_FLAG_\w+),\s*(""|AUDIO_TAG_APM_RESERVED_INTERNAL)\}', group):
            attrs.append(f'Attribute {{ stream: {values[stream]}, group: {groups[stream]}, '
                         f'content: {values[content]}, usage: {values[usage]}, flags: {int(values[flag], 0)}, '
                         f'tag: "{tag if tags.startswith("AUDIO") else ""}" }}')
    if not attrs or len(attrs) != strategy.count("AUDIO_SOURCE_DEFAULT"):
        raise ValueError(name)
    strategies.append(f'Strategy {{id:{sid}, name:"{name}", attributes:&[{",".join(attrs)}]}}')
if len(strategies) != 11 or len(groups) != 15:
    raise ValueError("incomplete policy")
text = """// Generated from AOSP android-15.0.0_r1 by tests/fixtures/system-server/audio_strategies.py.
// Copyright (C) The Android Open Source Project, Apache License 2.0.
use super::{Attribute, Strategy};

pub(super) const STRATEGIES: &[Strategy] = &[
""" + ",\n".join(strategies) + "];\n"
# EngineConfig::deserializeLegacyVolumeCollection leaves public ranges for
# AudioService.initStreamVolume. EngineBase clones the patch group for missing
# private streams. The default legacy XML has a PATCH group (0..100).
public_count = int(values["AUDIO_STREAM_ASSISTANT"]) + 1
text += "\n// (volume group, minimum, maximum) before initStreamVolume.\n"
text += "pub(super) const INITIAL_RANGES: &[(i32, i32, i32)] = &[\n"
for stream, group in groups.items():
    low, high = (-1, -1) if int(values[stream]) < public_count else (0, 100)
    text += f"({group}, {low}, {high}),\n"
text += "];\n"
# EngineBase::listAudioVolumeGroups walks the ordered volume group map.
# The phone configuration assigns one legacy stream to each group.
text += "\n// (group, name, stream) in the order returned by EngineBase.\n"
text += "pub(super) const VOLUME_GROUPS: &[(i32, &str, i32)] = &[\n"
for stream, group in sorted(groups.items(), key=lambda item: item[1]):
    text += f'({group}, "{stream}", {values[stream]}),\n'
text += "];\n"
text += f"\npub(super) const CALL_SCREEN_SUPPORTED: bool = {screen};\n"
subprocess.run(["rustfmt", "--edition", "2024"], input=text, text=True, check=True)
