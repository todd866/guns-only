"""Measure the course bar and glide diamond on rendered landing plates."""

from pathlib import Path
from math import atan2, cos, degrees, pi, sin
from statistics import mean, median
import sys

from PIL import Image, ImageStat


def check(folder, plate, side):
    with Image.open(folder / (plate + "-panel.png")) as sheet:
        assert sheet.size == (1024, 1024), sheet.size
        # Right MFD below the three engine dials. Sample in its original
        # texture pixels to keep the one-pixel position test meaningful.
        compass = sheet.convert("RGB").crop((0, 512, 512, 1024))
    pixels = compass.load()

    def green(x, y):
        red, value, blue = pixels[x, y]
        return value > 160 and value > red * 1.4 and value > blue * 1.2

    # An upright bar spans most of the middle band. Ignore the short fixed
    # marks, the compass rim and the heading readout below the card.
    bar = [x for x in range(140, 374) if sum(green(x, y) and pixels[x, y][1] > 200 for y in range(283, 333)) > 32]
    diamond = [y for y in range(169,410) if any(green(x, y) for x in range(447, 505))]
    if not side:
        assert not bar and not diamond, "Guidance still visible in flare"
        return
    assert bar and diamond, f"{plate} missing guidance"
    x, y = median(bar), (min(diamond) + max(diamond)) / 2
    # Both fixtures start three quarters of full scale off the beam.
    # Right and high calls for flying left and down. Pixel y increases downwards.
    assert abs(x - (255.5 - side * 0.75 * 0.34 * 256)) < 1, (plate, x)
    assert abs(y - ((256 + (side * 0.75 * 0.46 - 0.195) * 256) * 0.67 + 512 * 0.33 - 0.5)) < 1, (plate, y)
    print(plate, "course x", x, "glide y", y)


def indexer(folder, plate, expected):
    # Replay angles are 12.5 and 13.7 degrees with the corrected wing.
    with Image.open(folder / (plate + "-panel.png")) as sheet:
        rgb = sheet.convert("RGB")
        lamps = [rgb.crop((x, 0, x+66, 66)) for x in (0, 171, 341)]
        lenses = [lamp.getextrema() for lamp in lamps]
    lit = [i for i, channels in enumerate(lenses) if max(hi for _,hi in channels)>150]
    assert lit == [expected], (plate, lenses)
    # Bright cores clip on the sheet. Include the edges in the colour check.
    red,green,blue = ImageStat.Stat(lamps[expected]).sum
    if expected == 1:
        assert green > red and green > blue, lenses
    else:
        assert red > green > blue, lenses
    print(plate, "approach lens", expected)


def card_letters(folder, plate):
    # Recover north from the electronic compass, independently of the
    # mechanical card. Read all four printed letters in their local axes.
    with Image.open(folder / (plate + "-panel.png")) as sheet:
        rgb = sheet.convert("RGB")
        card = rgb.crop((512,512,768,768))
        mfd = rgb.crop((0,512,512,1024))
    def amber(x, y):
        red, green, blue = mfd.getpixel((x, y))
        return red > 165 and green > 95 and blue < 120

    dot = [(x,y) for y in range(169,512) for x in range(512) if amber(x, y)]
    assert dot, (plate, "missing magnetic north")
    xs, ys = zip(*dot)
    # The engine strip takes the top 33 percent of this tile.
    east = mean(xs) - 255.5
    up = (1-0.195)*256 - (mean(ys)+0.5-0.33*512)/0.67
    north = atan2(east, up)
    for i, rows in enumerate([[17,25,21,21,19,17,17], [31,16,16,30,16,16,31],
                              [15,16,16,14,1,1,30], [17,17,17,21,21,27,17]]):
        a = north + i*pi/2
        actual = []
        for y in range(-3,4):
            row = 0
            for x in range(-2,3):
                u,v = x*0.027, 0.693-y*0.027
                point = (int(128+128*(u*cos(a)+v*sin(a))), int(128+128*(u*sin(a)-v*cos(a))))
                row = 2*row + int(card.getpixel(point)[0]>145)
            actual.append(row)
        assert actual == rows, (plate, i, actual, rows)
    print(plate, "magnetic card", round(-degrees(north))%360, "N E S W checked")


def pedestal(folder):
    def face(name):
        with Image.open(folder / (name + "-panel.png")) as sheet:
            return sheet.convert("RGB").crop((512, 512, 768, 768))

    def yellow(image, x, y):
        red, green, blue = image.getpixel((x, y))
        return red > 170 and green > 100 and blue < 120

    for plate, side in [("check-right-high", 1), ("check-left-low", -1), ("Flare", 0)]:
        card = face(plate)
        bars = [x for x in range(64, 192) if sum(yellow(card, x, y) for y in range(98, 158)) > 48]
        if side:
            assert bars and abs(median(bars) - (127.5 - side*0.75*0.388*128)) < 1, (plate, bars)
        else:
            assert not any(yellow(card, x, y) for x in range(256) for y in range(256)), plate

    # The runway and card move left a quarter turn. The aircraft does not.
    card_before = face("check-left-low")
    expected = card_before.transpose(Image.Transpose.ROTATE_90)
    turned = face("check-quarter-turn")
    errors = []
    for y in range(256):
        for x in range(256):
            r = ((x-127.5)**2 + (y-127.5)**2)**0.5
            if 38 < r < 106:
                errors.append(abs(turned.getpixel((x,y))[0] - expected.getpixel((x,y))[0]))
            # The first deviation dots rotate 25 pixels from the centre.
            if r < 20:
                assert turned.getpixel((x,y)) == card_before.getpixel((x,y)), (x, y)
    # Bright wing, dark space above it. A blank centre cannot pass.
    assert turned.getpixel((143, 123))[0] > 180 and turned.getpixel((143, 116))[0] < 60
    assert sum(errors)/len(errors) < 1, sum(errors)/len(errors)
    assert sum(yellow(turned, x, y) for x in range(53, 78) for y in range(112, 144)) > 95
    print("Pedestal card, fixed aircraft and course deviation passed")


def attitude_guidance(folder):
    # First tile, below the angle-of-attack lamps. The two axes have
    # different pixel pitches, as on the actual model's screen atlas.
    for plate, side in [("check-right-high",1), ("check-left-low",-1),
                        ("check-quarter-turn",-1), ("Flare",0)]:
        with Image.open(folder / (plate + "-panel.png")) as sheet:
            p = sheet.convert("RGB").crop((0,0,512,512)).load()
        def yellow(x,y):
            red,green,blue = p[x,y]
            return red>165 and green>145 and blue<110
        xs = [x for x in range(120,392) if sum(yellow(x,y) for y in range(165,415))>160]
        ys = [y for y in range(168,417) if sum(yellow(x,y) for x in range(125,387))>165]
        if not side:
            assert not xs and not ys, "Attitude bars persisted into flare"
            continue
        assert xs and ys, (plate,xs,ys)
        assert abs(median(xs)-(255.5-side*0.75*0.43*256))<1, (plate,xs)
        assert abs(median(ys)-(0.14*512+(1+side*0.75*0.43)*0.86*256-0.5))<1, (plate,ys)
        print(plate, "attitude course", median(xs), "glide", median(ys))


def pedestal_tapes(folder):
    # The strips are rotated in the atlas. Read the colour band at the
    # fixed pointer and find the white/black boundary on the VVI card.
    for angle, fpm in [(10,-500),(12,0),(14,500),(18,1000),(-8,-7000),(36,7000)]:
        with Image.open(folder / f"tapes-{angle}-panel.png") as sheet:
            face = sheet.convert("RGB")
        def read(i, across, down):
            u = i/3 + .233 + down*.093
            return face.getpixel((int(u*512),int((.065+across*.043)*512)))

        if 10 <= angle <= 14:
            centres = [j for j in range(-45,46)
                       if (lambda r,g,b: g>180 and g>r+70)(*read(0,.53,j/47.6))]
            assert centres and abs(median(centres)-(angle-12)*6.9)<1.2, (angle,centres)
        for row in (-39,-31,-17,-9,9,17,31,39):
            here = max(-6000,min(6000,fpm))-row*1000/47.6
            bright = min(read(1,.53,row/47.6))>130
            assert bright == (0 < here <= 6050), (angle,fpm,row,here,bright)
        for i in (0,1):
            assert min(read(i,.91,0))>160, (angle,i,"missing fixed index")
        print("Pedestal tapes",angle,"degrees",fpm,"ft/min")


def flight_dials(folder):
    # Figure 2 in the flight instruments workbook. Angles are estimates
    # from the page, independent of how the shader interpolates each arc.
    cases = [(60,18.6,980), (100,39,1000), (150,90,1100), (200,141,1250),
             (300,192,9950), (400,231,10000), (600,279,11800),
             (850,339,12500), (900,339,12750)]

    def red(image, x, y):
        return image.getpixel((int((1+x)*128),int((1+y)*96)))[0]

    def bearing(image, radius, angle):
        a = angle*pi/180
        return red(image, radius*sin(a), -radius*cos(a))

    def check_tip(image, radius, expected, tag):
        # Measure the centre of the bright blade across its width.
        hits = [j/4 for j in range(-38,39) if bearing(image,radius,expected+j/4)>185]
        assert hits and abs(mean(hits))<1.1 and max(hits)-min(hits)>2, (tag, expected, hits)

    for knots, angle, feet in cases:
        with Image.open(folder / f"dial-{knots}-panel.png") as sheet:
            speed = sheet.convert("RGB").crop((512,768,768,960))
            altitude = sheet.convert("RGB").crop((768,768,1024,960))
        check_tip(speed, 0.807, angle, knots)
        check_tip(altitude, 0.55, feet%1000*0.36, feet)
        # Read seven segments at the centres of the five number wheels.
        masks = [63,6,91,79,102,109,125,7,127,111]
        samples = [(0,-0.68),(0.33,-0.34),(0.33,0.34),(0,0.68),
                   (-0.33,0.34),(-0.33,-0.34),(0,0)]
        def read_digit(face, centre, scale, digit):
            u,v = centre
            dx,dy = scale
            bits = sum(1<<j for j,(x,y) in enumerate(samples)
                       if red(face, u+x*dx, v+y*dy)>140)
            assert bits == (0 if digit==" " else masks[int(digit)]), (knots, feet, centre, digit, bits)

        for i, digit in enumerate(f"{feet:5}"):
            read_digit(altitude, ((i-2)*0.155-0.096,0), (0.155,0.157), digit)
        for i, digit in enumerate(f"{knots:3}"):
            read_digit(speed, ((i-1)*0.117-0.071,0.314), (0.117,0.137), digit)
        # Outside the marked range the window must not report a false Mach.
        hundredths = {100:50, 150:60, 200:70, 300:80, 400:90, 600:140, 850:220}.get(knots)
        text = f"{hundredths:03}" if hundredths is not None else "   "
        for x, digit in zip((-0.139,0.032,0.138), text):
            read_digit(speed, (x,-0.362), (0.106,0.106), digit)
        assert (red(speed,-0.052,-0.298)>140) == (hundredths is not None)
        print(knots, "knots", angle, "degrees", feet, "feet")


if __name__ == "__main__":
    flight_dials(Path(sys.argv[1]))
    attitude_guidance(Path(sys.argv[1]))
    pedestal_tapes(Path(sys.argv[1]))
    for name in ["check-left-low", "check-quarter-turn", "Flare"]:
        card_letters(Path(sys.argv[1]), name)
    pedestal(Path(sys.argv[1]))
    indexer(Path(sys.argv[1]), "Final", 2)
    indexer(Path(sys.argv[1]), "Flare", 1)
    for name, direction in [("check-right-high", 1), ("check-left-low", -1), ("Flare", 0)]:
        check(Path(sys.argv[1]), name, direction)
