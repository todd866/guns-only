# The maps' files

`tools/world/alaska/` makes the three files of the Alaska map from open data: see its README.md.

# world.gwp and alaska.gwp, format GOWORLD1

Little endian. Reader: `guns_world::Pack`. It decodes the whole file in 1.1 s on one thread of a Colab CPU; tiles are independent, so decode in parallel.

| Offset | Type | Meaning |
|---|---|---|
| 0 | 8 bytes | `GOWORLD1` |
| 8 | u32 | version in the low half: 1, or 2, which has the map's number in the high half (`guns_world::maps`) |
| 12 | u32 | tile count N |
| 16 | u64 | offset of first tile body |
| 24 | u64 | file length |
| 32 | N x 40 bytes | directory |

Directory entry: u8 layer, u8 level, u16 tx, u16 ty, u16 side, u64 offset, u32 compressed bytes, u32 raw bytes, f32 base, f32 step, u32 coding (1 = height, 0 = plain bytes), u32 zero. Bodies are zstd frames. The directory is sorted coarse first (horizon, then near level 4 down to 0, then cover and tint), so a partial download already gives a flyable world.

| Layer | Content | Grid | Tiles | Size |
|---|---|---|---|---|
| 0 | near height, levels 0 to 4 | 4096 nodes at 30 m, halving per level | 256 | 12.1 MB |
| 1 | far height, levels 0 to 2 | 1024 nodes at 480 m, halving | 256 | 1.3 MB |
| 2 | cover class, u8 | 8192 cells at 15 m | 512 | 3.2 MB |
| 3 | mosaic tint, u8, two 4-bit values | 4096 texels at 30 m | 256 | 6.3 MB |
| 4 | far forest (low 4 bits) and field (high 4 bits) share | 2048 texels at 240 m | 512 | 1.7 MB |
| 5 | far water share, u8 | 2048 texels at 240 m | 512 | 0.1 MB |

Row 0 is south, column 0 is west. Near node (i, j) at level L: east = i * 30 * 2^L - 61440, north = j * 30 * 2^L - 61440. Far: spacing 480 * 2^L, origin -245760. Cover and tint values are areas: texel i covers [origin + i * size, + size).

**Height coding.** Raw body = side² low bytes, then side² high bytes. z = low | high << 8; d = (z >> 1) xor -(z & 1). q = d + prediction, where prediction = west + south - southwest (missing neighbours: only the one that exists; 0 at the corner). Height = base + q * step. Steps are 0.1, 0.2 or 0.4 m by roughness; worst error 0.20 m.

**Mips** are node centred: 3 x 3 tent average plus a quarter of the way to the local maximum, which keeps far ridges sharp. Far level 0 inside the near square equals near level 4 exactly.

**Cover classes.** 0 forest, 1 shrub, 2 meadow, 3 former field, 4 gravel or bare, 5 water, 6 wetland. The first map has no settlement, road or airfield class, by design. Alaska adds 7 ice, 8 mud that is bare at low tide, 9 town.

**Tint.** Low 4 bits: greenness on open ground, conifer share in forest. High 4 bits: brightness. 0 to 15.

**Alaska.** The middle of the map is 61.31 N 149.15 W. Height steps may also be 0.8 m, on the steepest ground; worst error 0.40 m. Where the tint lies on water its low half says how silty the water is and its high half how blue against brown. The high half of layer 4 is the share of glacier, because there are no old fields.

# alaska.gwr, format GOROADS1

Roads and railways as a graph. Reader: `guns_world::roads`.

| Kind | OpenStreetMap | Usual speed, m/s |
|---|---|---|
| `Motorway` 0 | motorway, each direction its own way | 29 |
| `Trunk` 1, `Primary` 2, `Secondary` 3, `Tertiary` 4 | the same names | 27, 22, 20, 18 |
| `Street` 5 | residential, unclassified | 13 |
| `Service` 6 | service: yards, drives, car parks | 6 |
| `Track` 7 | track: farm and forest tracks | 7 |
| `Link` 8 | ramps between big roads | 18 |
| `Rail` 9 | railway=rail | 22 |
| `Taxiway` 10 | aeroway=taxiway, for aircraft on the ground | 8 |

`Surface`: `Asphalt` 0, `Concrete` 1, `Gravel` 2, `Dirt` 3, `Rails` 4. **Dust: gravel and dirt.** Where the
survey names no surface it is worked out from the kind and the place (tracks are dirt; small roads far from a town
are gravel), so a given back road may in truth be paved.

## Rules for things that move

- Drive on the right. The middle of a lane is `width / lanes / 2` from the edge of its lane; for a way that is not
  `one_way`, the lanes to the right of the line go `from -> to`.
- A node may join a `Rail` way and a road: that is a level crossing, not a turning.
- A node with one way is a dead end, or the edge of the map.
- `deck` gives the ground's own height except on a bridge, where it runs straight between the two banks. The road is drawn
  0.1 m above the ground, and the ground under each road has been graded smooth.
- Skip `tunnel` ways: they are kept only so that the graph stays joined, and are not drawn.
- Weighting traffic: vehicles a kilometre of about 12 motorway, 8 trunk and primary, 4 secondary, 2 tertiary, 0.5
  street, 0.1 track look right by day. That is a judgement, not a count.

## Layout of the file

Little endian. Header, 32 bytes: `GOROADS1`, u32 version 1, u32 nodes N, u32 ways W, u32 points P, u32 bytes of the
body unpacked, u32 zero. Then one zstd frame holding these columns, one after another:

| Column | Type | Meaning |
|---|---|---|
| node east, node north | N x i32 each | quarter metres from the middle of the map |
| way from, way to | W x u32 each | node numbers |
| way points | W x u16 | points strictly between its two nodes |
| kind, surface, width, lanes, speed, flags | W x u8 each | width in quarter metres; speed in m/s; flags 1 one way, 2 bridge, 4 tunnel |
| point east, point north | P x i16 each | quarter metres on from the point before, starting at the `from` node |

No step between two points is longer than 2 km. Points are within 0.4 m of the survey's line.

# alaska.gwt, format GOTOWNS1

Buildings, paved lots and small airstrips. Reader: `guns_world::towns`. Little endian. Header, 36 bytes: `GOTOWNS1`, u32 version 1,
u32 buildings B, u32 lots L, u32 corners C, u32 airstrips S, u32 bytes of the body unpacked, u32 zero. Then one zstd frame of columns.
"Halves" are u16 values written as all the low bytes and then all the high ones.

| Column | Type | Meaning |
|---|---|---|
| buildings in each square | 1024 x u32 | 32 x 32 squares of 3.84 km, south-west first, a row at a time |
| east, north | B halves each | sixteenths of a metre from the square's south-west corner |
| heading | B halves | of the long side, 65536ths of half a turn |
| length, width | B halves each | quarter metres |
| height | B x u8 | half metres |
| build | B x u8 | 0 house, 1 block, 2 shed, 3 hangar, 4 tower, 5 barn, 6 tank, 7 trailer, 8 mast, 9 glasshouse, 10 pylon, 11 silo, 12 a length of fence, 13 a dock, 14 a light aircraft, 15 one on floats, 16 an airliner, 17 a large freighter (for 14 to 17, a height of 100 m or more means take 100 off and turn it round), 18 shipping containers |
| lot kind | L x u8 | 0 car park, 1 apron |
| triangles in each lot | L x u16 | |
| lot origin east, north | L x i32 each | quarter metres |
| corner east, north | C halves each | signed quarter metres from the lot's origin; three to a triangle |
| airstrip ends | S x i32, four times | east and north of one end, then the other, quarter metres |
| airstrip width, surface | S x u8 each | half metres; 0 grass, 1 gravel |

A building with a crooked plan is several boxes. Footprints are surveyed; heights, except where the survey has them, are invented.
