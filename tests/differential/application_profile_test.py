import unittest

from application_profile import intervals


class Intervals(unittest.TestCase):
    def setUp(self):
        self.log = "\n".join(f"12-15 14:02:00.{i}00 22 22 {text}" for i, text in enumerate((
            "Heap() entering", "InitDefaultPublicLibraries for_preload=1",
            "Load /system/lib64/libaether_framework_binder.so using system ns",
            "JavaBinder: Java code calling transact", "JavaBinder: Java code calling transact",
            "I AetherActivityProbe: application package=fixture")))

    def test_nested_gap_is_not_an_additional_stage(self):
        result = intervals(self.log, 22)
        self.assertEqual(result["largest_intercall_ms"], 100)
        self.assertEqual(result["java_transacts"], 2)
        self.assertEqual(result["first_call_to_app_ms"], 200)
        self.assertEqual(sum(v for k, v in result.items() if "_to_" in k), 500)

    def test_unrelated_thread_or_reversed_clock(self):
        for bad in (self.log.replace("22 22", "22 23", 1), self.log.replace(".400", ".100")):
            with self.assertRaises(ValueError):
                intervals(bad, 22)


if __name__ == "__main__":
    unittest.main()
