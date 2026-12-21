"""Local parser controls. Actual extractor behavior requires the Android run."""
import unittest

from extractor_reference import INPUTS, expected, sources, validate, verify_bytes


def fixture():
    corpus = {}
    lines = []
    for name, (source, digest) in sources(INPUTS).items():
        data = source.read_bytes()
        verify_bytes(data, digest)
        corpus[name] = data
        metadata, packets, seeks = expected(name, data)
        lines.append("|".join(("file", name, *metadata)))
        for index, (size, time, valid, sha) in enumerate(packets):
            lines.append(f"packet|{name}|{index}|{size}|{time}|1|{valid}|{sha}")
        lines.append(f"eof|{name}|-1|-1|-1|-1")
        for requested, size, time, valid, sha in seeks:
            lines.append(f"seek|{name}|{requested}|{size}|{time}|1|{valid}|{sha}")
        lines.append(f"short|{name}|0|-1|-1")
        lines.append(f"noMagic|{name}|IOException")
    lines += [f"done|{len(corpus)}", "INSTRUMENTATION_CODE: -1"]
    lines[0] = "INSTRUMENTATION_RESULT: extractor=" + lines[0]
    return corpus, "\n".join(lines) + "\n"


class ExtractorReport(unittest.TestCase):
    def test_oracle_and_negative_controls(self):
        corpus, report = fixture()
        validate(report, corpus)
        for bad in ("Exception in thread \"test\"\n" + report,
                    "diagnostic\nException in thread \"test\"\n" + report,
                    report.replace("audio/vorbis", "audio/opus", 1),
                    report.replace("|47104|", "|47105|", 1),
                    report.replace("eof|notes.ogg|-1", "eof|notes.ogg|0"),
                    report.replace("short|notes.ogg|0", "short|notes.ogg|1"),
                    report.replace("noMagic|notes.ogg|IOException", "noMagic|notes.ogg|accepted"),
                    report.replace("INSTRUMENTATION_CODE: -1", "INSTRUMENTATION_CODE: 0")):
            self.assertNotEqual(report, bad)
            with self.assertRaises(ValueError):
                validate(bad, corpus)


if __name__ == "__main__":
    unittest.main()
