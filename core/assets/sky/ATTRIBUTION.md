# Star catalogue source and credit

`bsc5.bin` is a compact derived table of positions (J2000 right ascension and declination), visual magnitudes (`Vmag`), and `B-V` colour indices for the 9,096 stellar entries in the **Yale Bright Star Catalogue, 5th Revised Edition**, complete to visual magnitude 6.5 (8,404 stars with Vmag <= 6.50, plus 692 catalogue entries from 6.51 to 7.96).

## Source

- **Catalogue:** Hoffleit, D. & Warren, W. H. Jr. (1991), *The Bright Star Catalogue, 5th Revised Ed.* (Preliminary Version), Yale University Observatory, VizieR catalogue **V/50** (<https://cdsarc.cds.unistra.fr/viz-bin/cat/V/50>).
- **Access service:** Retrieved via the VizieR catalogue access tool, Centre de Données astronomiques de Strasbourg (CDS), Strasbourg, France (DOI: `10.26093/cds/vizier`, Ochsenbein, Bauer & Marcout 2000, A&AS 143, 23).

## Licence and terms

- Astronomical star coordinates, magnitudes, and colour indices are factual scientific measurements openly distributed by CDS/VizieR (<https://cds.unistra.fr/vizier-org/licences_vizier.html>) for free public download and use without registration.
- CDS requests citing the original catalogue (Hoffleit & Warren 1991) and acknowledging the VizieR service (CDS, Strasbourg, France, DOI `10.26093/cds/vizier`), without using CDS/VizieR logos or implying endorsement.
- The credit is shown in the game's Credits screen (`core/crates/guns-app/src/hud.rs`).

## Modifications

- Raw TSV downloaded from VizieR `V/50/catalog` and kept outside the repository.
- 14 non-stellar / coordinate-less entries omitted; remaining 9,096 stars sorted brightest-first and packed into 8 bytes per star (`ra_u16`, `dec_i16`, `vmag_cmag`, `bv_cmag`) by `build.py`.
- For the 310 entries lacking a measured `B-V` colour index, `B-V` is estimated from the catalogued spectral type (`SpType`).
- Star colours are computed from `B-V` via the Ballesteros (2012) effective-temperature formula and Planckian chromaticity; the faint Milky Way background band is oriented to the J2000 Galactic plane. Not for navigation.
