import unittest
from unittest.mock import patch

from codec_reference import COMPONENT, PACKAGE, validate


def report():
    rows = [f"INSTRUMENTATION_RESULT: codec=identity|{PACKAGE}|7|10009|10009"]
    for index in range(2):
        rows.append(f"codec|own.ogg|{index}|{COMPONENT}|48000|2|2|1|8|32|{'a'*64}|0|0|eos")
    return "\n".join(rows + ["done|1", "INSTRUMENTATION_CODE: -1", ""])


class CodecReferenceTest(unittest.TestCase):
    @patch("codec_reference.SDK_PCM_DIGESTS", {"own.ogg": "a"*64})
    @patch("codec_reference.ogg_packets", return_value=([{"granule": 8}], []))
    @patch("codec_reference.expected", return_value=(("100", "audio/vorbis", "48000", "2"), [(12, 0, -1, "")], []))
    def test_metadata_flush_and_fatal(self, _expected, _ogg):
        valid = report()
        corpus = {"own.ogg": b"synthetic"}
        self.assertEqual(validate(valid, corpus)["own.ogg"]["frames"], 8)
        for wrong in (valid.replace("|10009|10009", "|0|0"), valid.replace("|1|8|32|", "|1|7|28|"),
                      valid.replace("|2|1|8|", "|4|1|8|"), valid.replace("|eos", "|missing"),
                      valid.replace("|0|0|eos", "|1|0|eos"), valid.replace("-1\n", "0\n"),
                      valid.replace("a"*64, "b"*64, 1), valid.replace("a"*64, "b"*64), valid + 'Exception in thread "codec"\n',
                      valid.replace("done|1", "done|2"), valid + valid):
            with self.assertRaises(ValueError):
                validate(wrong, corpus)


if __name__ == "__main__":
    unittest.main()
