import unittest
import struct
import zlib
from pc_samples import category, resolver, samples


class Sampling(unittest.TestCase):
    def test_packets(self):
        crc = zlib.crc32(struct.pack('<4I', 2, 0x40374700, 0x42000000, 0))
        text = f'PCS 1 4037470042000000\nPCS 2 \npcs_crc={crc:08x}\n'
        self.assertEqual(samples(text, 2), [[0x40374700, 0x42000000], []])
        for damaged in (text.replace('4700', '4701'), text.replace('PCS 2', 'PCS 3')):
            with self.assertRaises(ValueError):
                samples(damaged, 2)

    def test_boundaries(self):
        resolve = resolver('42001100 00000008 T body_0042\n42001110 00000010 t gb_read8\n')
        self.assertEqual(category(resolve(0x42001107)), 'compiled')
        self.assertEqual(category(resolve(0x42001110)), 'memory')
        self.assertEqual(category('memcmp'), 'bulk memory')
        self.assertEqual(category('inkboy::guest::ppu::complete_row'), 'PPU')
        self.assertEqual(resolve(0x42001108), 'unknown')
        self.assertEqual(resolve(0), 'unknown')


if __name__ == '__main__':
    unittest.main()
