let zone = textureSampleLevel(near_land, blended, uv, 6.0).w * 5.0;
    let line = mix(-400.0, 1400.0, smoothstep(0.3, 2.0, zone));
    if (zone < 3.5 && ground > line || cover.a > 0.4 || zone > 4.5) { return nowhere; }
