# Pacific coast study

Run from the repository root with Python, numpy, scipy, rasterio and Pillow
in a local environment. The four scripts share a cache under core/target/coast.

    export OPENBLAS_NUM_THREADS=1 OMP_NUM_THREADS=1
    for step in fetch land pictures views
    do
        nice core/target/coast/venv/bin/python tools/world/coast/$step.py || exit 1
    done

Start with out/map.png. The table columns are name, latitude, longitude,
diameter in km, east and north in km from the centre, and climate.
The grayscale climate image runs from 0 to 255 in steps of 51 for Arctic,
snow forest, rainforest, redwood, dry hills and desert. Rows start in the
south. Heights are float32 metres on the FORMAT.md grids.

How the land is made. Each place is the real land at its true size, north
up. Between them lie turned slices of the same surveys along a diagonal
shelf, with an invented shore. The two are joined by the distance to the
shore, not by height, so that one coast runs on into the next, and the edge
of each place wanders. No wall by the sea is steeper than a fjord's. Then
each road takes the cheapest way over the ground, and the land is bent to
it: a wide valley or pass where it would have to cut deep.

Every tile a place or its surroundings touch must be fetched. One left out
reads as sea and gives a ruler-straight shore. A 404 is open ocean.

Known faults. North of the Inside Passage the road is up to 300 m off the
old ground, so some valleys are deep, and there is one wall of 200 m by a
hairpin west of Hatcher Pass. Turnagain Arm's road does not yet follow the
water. Last leg too long at 22 minutes. No rivers or lakes. views.py still
stands where the first version's places were.

Source is Copernicus DEM GLO-90 from the same bucket as the Alaska tools.
Keep the elevation notices in core/assets/world/ATTRIBUTION.md with the
outputs. Modified by reprojection, blending, smoothing and grading.
For a playable map add a separate identity, centred mips, cover, tint,
water, packed height tiles, roads with engineered crossings, and local
airfield and settlement data. See core/assets/world/FORMAT.md.

## Pictures in the game

Install zstandard in the same environment and run
`nice core/target/coast/venv/bin/python tools/world/coast/pack.py`.
The three files in `core/target/coast/pack` are local study outputs.
The packer calls towns.py to place buildings, lots and street connections on
the graded land. Run towns.py on its own to print camera positions. It checks
both triangles of the height cells and keeps a margin for height rounding.
The coast study uses a few of the existing building types as markers. Pylons
plant palms, trailers give the hotel footprints, masts mark the two skyline
landmarks and barns carry the timber houses. A pier marks the landward end of
a dock. The renderer extends it to the water. These conventions apply to
map 3 only.
Map 3 uses the high tint nibble for the six climate zones, with three steps
per zone. The low nibble carries greenness. The main road is 8 m wide and
the inland road 7 m. The ferry is a gap in the road.

From core, build guns-tools with the quick profile. Draw the whole study
with `./gpu-env target/quick/guns land pacific target/coast/views 1920x1080 1`
after creating the destination directory. Use pacific-arctic, pacific-hatcher,
pacific-arm, pacific-passage, pacific-vancouver, pacific-volcano, pacific-dunes,
pacific-redwood, pacific-strait, pacific-cliff, pacific-basin or pacific-coast
for a single picture.

## Drive the study

From `core`, use the same local pack and a build of `guns-tools`. The native
shell still opens the shipping map. These commands exercise the Pacific
driving simulation without installing anything or writing a player save.

    target/quick/guns drive target/coast/views 1152x648 coast mac survey
    target/quick/guns drive target/coast/south 1152x648 coast mac "Las Vegas" "Baja beach"
    target/quick/guns drive target/coast/field 1152x648 coast tv 51500 -22950 0

Use either quality preset on the rendering host. The survey lists adjacent
stops in table order. Zero points means no route. A named pair follows the
right lane with the guest driver. A position uses metres east and north and
degrees clockwise from north. Omit the position to start on the Vegas driveway.
Each launch streams four seconds to `coast.mp4` through ffmpeg and checks
save restoration. Timings include GPU readback and exclude video encoding.
They measure the host that ran the command. The TV preset alone cannot
measure a physical Apple TV.

For the town and bridge pictures, from core use

    mkdir -p pacific-pictures
    ./gpu-env target/quick/guns land pacific-towns pacific-pictures 1920x1080 1 mac

Use pacific-time instead of pacific-towns, on a machine with a graphics card, for the
milliseconds of a whole frame at driving speed in eleven places. Pass tv in place of mac for the television settings. Use pacific-cost for the
three street comparisons and hood-downtown-noon for the Alaska comparison.
The printed geometry counts cover the whole land pass. Test the actual packed
roads, buildings and ground with

    cargo test --locked --profile quick -p guns-tools pacific_streets_and_footprints -- --ignored

## Native Pacific Free Drive

Build the pack first. For private Mac or Apple TV builds, set the Xcode build
setting `GUNS_PACIFIC=YES` and use a separate configuration build directory.
The build copies only pacific.gwp, pacific.gwr and pacific.gwt from
core/target/coast/pack into the Pacific resource folder. Launch that build
with `--pacific` to start driving at Vegas or resume the last Pacific drive.
Ordinary launches retain their existing maps and saves. This is a development
launch option. The atlas does not yet cover the Pacific destinations.

From core, exercise the normal game controller path on a rendering host:

    target/quick/guns drive target/qa-live-coast 1152x648 coast mac live
    target/quick/guns drive target/qa-pair-coast 1152x648 coast tv pair

For either mode append east, north and heading in degrees to start on a
particular street. For example, drive north along the Vegas boulevard with

    target/quick/guns drive target/qa-boulevard 1152x648 coast tv pair 51735.325 -24031.75 0

The pair check joins a second pad and requires both cars to advance.
The run covers 15 seconds of simulated driving at 50 Hz. It retains four
frames and checks that the moving sun updates the terrain shadows incrementally.
After 15 warmup frames, timings cover the controller update, scene submission,
HUD and synchronous GPU wait. Readback and PNG encoding follow the timer.
Submission can overlap GPU work. The remaining wait is only the tail of that
work. These fixed-size runs exclude presentation and dynamic resolution.
Use on-device frame intervals to judge the TV frame rate.
