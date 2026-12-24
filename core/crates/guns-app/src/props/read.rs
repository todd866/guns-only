//! Reads a file of them: `[id]` and its headings, then the next. A line that begins with # is for whoever reads the file.

use super::{Kind, Prop};
use crate::inbox::mail::{Fault, heading, needs};
use crate::radio::programme::days;

/// `before` is how many lines came before it, in a pack.
pub fn props(text: &str, before: usize) -> Result<Vec<Prop>, Vec<Fault>> {
    let (mut out, mut faults): (Vec<(Prop, [bool; 2])>, _) = (Vec::new(), Vec::new());
    for (i, line) in text.lines().map(str::trim).enumerate().filter(|(_, l)| !l.is_empty() && !l.starts_with('#')) {
        let line_of = i + 1 + before;
        let mut wrong = |what: String| faults.push(Fault { line: line_of, what });
        if let Some((id, None)) = heading(line) {
            if out.iter().any(|(p, _)| p.id == id) {
                wrong(format!("there are two things called {id}"));
            }
            out.push((Prop { line: line_of, id: id.into(), kind: Kind::Cones, at: [0.0; 2], heading_deg: 0.0, size: 0, days: [0, u32::MAX], needs: Vec::new(), blocks: false }, [false; 2]));
            continue;
        }
        let Some((p, has)) = out.last_mut() else {
            wrong("it begins with [a name]".into());
            continue;
        };
        let (key, value) = line.split_once(':').map_or((line, ""), |(k, v)| (k.trim(), v.trim()));
        let number = |t: &str| t.trim().parse::<f64>().ok().filter(|v| v.is_finite());
        let read = match key {
            "kind" => Kind::WORDS.iter().find(|(w, _)| *w == value).map(|(_, kind)| (p.kind, has[0]) = (*kind, true)),
            "at" => value.split_once(' ').and_then(|(e, n)| Some([number(e)?, number(n)?])).map(|at| (p.at, has[1]) = (at, true)),
            "heading" => number(value).map(|h| p.heading_deg = h),
            "size" => value.parse().ok().filter(|n| *n > 0).map(|n| p.size = n),
            "days" => days(value).map(|d| p.days = d),
            "needs" => needs(value, 0).map(|n| p.needs = n),
            "blocks" if value == "yes" => { p.blocks = true; Some(()) }
            _ => None,
        };
        if read.is_none() {
            wrong(format!("cannot read this: \"{line}\""));
        }
    }
    for (p, has) in &mut out {
        for (what, has) in ["kind", "at"].iter().zip(has) {
            if !*has {
                faults.push(Fault { line: p.line, what: format!("{} does not say {what}", p.id) });
            }
        }
        let (usual, most) = p.kind.size();
        if p.size > most {
            faults.push(Fault { line: p.line, what: format!("{} is of size {}, and {most} is the most", p.id, p.size) });
        }
        p.size = if p.size == 0 { usual } else { p.size };
    }
    if faults.is_empty() { Ok(out.into_iter().map(|(p, _)| p).collect()) } else { Err(faults) }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = "# Remarks.\n[mast-1]\nkind: mast\nat: -100.5 200\nheading: 45\nsize: 3\ndays: 2-4\nneeds: kept, not lost\n\n[works]\nkind: road-works\nat: 1 2\nblocks: yes\n";

    #[test]
    fn it_is_read() {
        let all = props(GOOD, 0).expect("it is sound");
        let m = &all[0];
        assert_eq!((m.kind, m.at, m.heading_deg, m.size, m.days, m.needs.len(), m.blocks), (Kind::Mast, [-100.5, 200.0], 45.0, 3, [2, 4], 2, false));
        assert_eq!((all[1].size, all[1].days, all[1].blocks), (18, [0, u32::MAX], true));
    }

    #[test]
    fn what_is_wrong_is_said_with_its_line() {
        let lines = |text: &str| props(text, 10).expect_err("it is wrong").iter().map(|f| f.line - 10).collect::<Vec<_>>();
        assert_eq!(lines("kind: mast\n"), [1]);
        assert_eq!(lines(&GOOD.replace("kind: mast", "kind: mist")), [3, 2]);
        assert_eq!(lines(&GOOD.replace("-100.5 200", "-100.5")), [4, 2]);
        assert_eq!(lines(&GOOD.replace("size: 3", "size: 99")), [2]);
        assert_eq!(lines(&GOOD.replace("[works]", "[mast-1]")), [10]);
        assert_eq!(lines(&GOOD.replace("blocks: yes", "blocks: no")), [13]);
    }
}
