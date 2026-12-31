"""Run after pictures.py, with the coast environment."""
import unittest

import numpy as np
from scipy.spatial import cKDTree

import rivers
import lakes
import towns


class Rivers(unittest.TestCase):
    def test_lakes(self):
        height = towns.height.copy()
        cover = np.zeros_like(height, dtype=np.uint8)
        lakes.lakes(height, cover)
        y,x = np.where(cover == 5)
        points = np.column_stack((x,y))*30 - 61440
        self.assertGreater(towns.roads.query(points)[0].min(), 100)
        self.assertEqual(len(np.unique(height[y,x])), 2)
        for patch, wet, level in lakes.pools(towns.height):
            self.assertTrue(np.all(height[patch][wet] == level))
            self.assertTrue(np.all(height[patch][wet] > towns.height[patch][wet]))

    def test_courses(self):
        towns.layout()
        buildings = cKDTree([row[0] for row in towns.buildings])
        road = cKDTree(towns.route)
        count = 0
        for mouth, line, level, width, _ in rivers.channels(towns.height):
            count += 1
            self.assertEqual(level[0], 0)
            self.assertTrue(np.all(np.diff(level) > 0))
            self.assertTrue(np.all(np.diff(width) < 0))
            self.assertTrue(np.allclose(width[[0, -1]], [60, 10]))
            self.assertGreater(buildings.query(line)[0].min(), 150)
            self.assertGreater(np.linalg.norm(line - towns.middle, axis=1).min(), 300)
            self.assertLess(road.query(line)[0].min(), 50)
        self.assertEqual(count, len(rivers.OUTLETS))


if __name__ == '__main__':
    unittest.main()
