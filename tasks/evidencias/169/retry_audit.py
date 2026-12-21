"""Read-only G11.17 oracle for the owned historical EntropyMixer log."""
import re

EVENT = re.compile(r"^\S+\s+\S+\s+(\d+)\s+\d+\s+[A-Z]\s+EntropyMixer: (.*)$")
WRITE_DENIED = "Error writing to /dev/urandom"
EACCES = "java.io.FileNotFoundException: /dev/urandom: open failed: EACCES (Permission denied)"
SEED_UPDATED = {"Created seed file", "Updated seed file"}


def entropy_mixer(text, pid):
    rows = []
    for line in text.splitlines():
        if "EntropyMixer:" not in line:
            continue
        match = EVENT.fullmatch(line)
        if match is None or int(match[1]) != pid:
            raise ValueError("malformed or foreign EntropyMixer event")
        rows.append(match[2])
    events = [message for message in rows if message.startswith("Error ")]
    if events != [WRITE_DENIED] or rows.count(EACCES) != 1:
        raise ValueError("EntropyMixer did not preserve the sole write refusal")
    if any("seed file won't be updated" in message for message in rows):
        raise ValueError("EntropyMixer did not update its private seed")
    updates = sum(message in SEED_UPDATED for message in rows)
    if updates != 2:
        raise ValueError("expected boot and shutdown seed updates")
    return dict(write_denied=True, read_errors=0, seed_updates=updates)
