import struct
from cache_windows import windows
import unittest
import zlib

from deadlines import compare, violations
from frames import board, frames, simulated


class Deadlines(unittest.TestCase):
    def test_boundary_and_cross_window(self):
        # 65,536 dots is exactly 15,625 us. The first frame spans two rows.
        data = [(1, 32768, 0, 7000, 0, 7100), (2, 32768, 1, 8625, 80, 9000)]
        data += [(2, 65536, 1, n, 0, n) for n in (14062, 14063, 15626, 20313)]
        result = frames(data)
        self.assertEqual([r['band'] for r in result], ['near','ok','near','late','severe'])
        self.assertEqual(result[0]['pack_us'], 2)
        self.assertEqual(result[0]['margin_us'], 0)
        with self.assertRaises(ValueError):
            frames(data[:1])

    def test_capture(self):
        raw = struct.pack('<4I', 70224 | 1 << 31, 17000, 80, 19000)
        log = ('core_khz=40000\ncore_khz=39998\n'
               'row=1 slices=1 cycles=70224 frames=1 late=1 peak_us=17000\n'
               f'TRACE 0 {raw.hex()}\ntrace_crc={zlib.crc32(raw):08x} count=1\n')
        self.assertEqual(frames(board(log))[0]['band'], 'late')
        measured = log.replace('peak_us=17000', 'peak_us=17000 imiss=4 ibus=100')
        slices, counters = windows(measured)
        self.assertEqual(slices, [(1, 70224, 1)])
        self.assertEqual(counters[1], dict(misses=4, accesses=100, frames=1,
                                           over15=1, work_us=17000))
        for bad in ['0', '3']:
            with self.assertRaises(ValueError):
                windows(measured.replace('ibus=100', 'ibus=' + bad))
        with self.assertRaises(ValueError):
            windows(measured, 2)
        probe = 'P 5000 700\nF 1 70224 1 1024 144\n'
        result = compare(log, log, probe=probe)
        self.assertEqual(result[0]['distinct_sites'], 700)
        with self.assertRaises(ValueError):
            compare(log, log, probe=probe.replace('70224', '70228'))
        for field in ['TRACE 0', 'frames=1', 'count=1', 'core_khz=40000', raw.hex()]:
            with self.assertRaises(ValueError):
                frames(board(log.replace(field, field + '1')))

    def test_strict_limit_and_alignment(self):
        def trace(cost, ticks=70224):
            raw = struct.pack('<4I', ticks | 1 << 31, cost, 80, 19000)
            return ('core_khz=40000\ncore_khz=39998\n'
                    f'row=1 slices=1 cycles={ticks} frames=1 late=0 peak_us={cost}\n'
                    f'TRACE 0 {raw.hex()}\ntrace_crc={zlib.crc32(raw):08x} count=1\n')
        self.assertEqual(compare(trace(15000), trace(14999), strict=True)[0]['status'], 'recovered')
        self.assertEqual(compare(trace(14999), trace(15000), strict=True)[0]['status'], 'lost')
        self.assertEqual(compare(trace(15000), trace(15000))[0]['status'], 'held')
        self.assertEqual(compare(trace(15001), trace(15000))[0]['status'], 'recovered')
        self.assertEqual(compare(trace(15000), trace(15001))[0]['status'], 'lost')
        with self.assertRaises(ValueError):
            compare(trace(15000), trace(14999, 70228))

    def test_every_frame_gate(self):
        data = [dict(after_us=w) for w in (14999, 15000, 15001, 44000)]
        self.assertFalse(violations(data[:2], 15000))
        self.assertEqual(violations(data, 15000), data[3:1:-1])
        self.assertEqual(violations(data, 15000, strict=True), data[3:0:-1])

    def test_probe(self):
        row = 'R 1 70224 738 1234 state=aa mono=bb\n'
        log = 'T 1 23456\n' + row + 'COMPLETE\n'
        probe = 'F 1 70224 1 100 144\n' + row
        result = frames(simulated(log, probe), True)
        self.assertNotIn('band', result[0])
        for field in ['F 1', '70224', 'mono=bb']:
            with self.assertRaises(ValueError):
                frames(simulated(log, probe.replace(field, field + '1')), True)


if __name__ == '__main__':
    unittest.main()
