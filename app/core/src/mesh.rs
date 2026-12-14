//! STL einlesen und Geometrie tatsächlich untersuchen.

use crate::{Ergebnis, Fehler};
use serde::Serialize;
use std::collections::{HashMap, HashSet};

type P = [f64; 3];

#[derive(Debug, Clone)]
pub struct Mesh {
    pub punkte: Vec<P>,
    pub dreiecke: Vec<[usize; 3]>,
    /// Dreiecke, die schon im STL zwei gleiche Ecken hatten.
    pub entartet: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct MeshInfo {
    pub dreiecke: usize,
    pub punkte: usize,
    pub masse: P,
    pub volumen_mm3: f64,
    pub oberflaeche_mm2: f64,
    pub geschlossen: bool,
    pub manifold: bool,
    pub offene_kanten: usize,
    pub mehrfach_kanten: usize,
    pub falsch_orientierte_kanten: usize,
    pub nicht_manifold_punkte: usize,
    pub entartete_dreiecke: usize,
    /// Getrennte Körper; innere Hohlräume zählen nicht mit.
    pub koerper: usize,
    pub hohlraeume: usize,
    /// Durchgangsöffnungen (topologisches Geschlecht), nur bei gültigem Mesh.
    pub durchbrueche: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DruckInfo {
    /// Kleinste gemessene Wandstärke (1-%-Quantil der Stichprobe).
    pub min_wand_mm: Option<f64>,
    /// Anteil der Messpunkte mit weniger als 1,2 mm Wandstärke.
    pub anteil_duenn: f64,
    pub stichproben: usize,
    /// Größte zusammenhängende Fläche mit mehr als 45 Grad Überhang.
    pub groesster_ueberhang_mm2: f64,
    pub auflageflaeche_mm2: f64,
}

fn sub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn kreuz(a: P, b: P) -> P {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn skalar(a: P, b: P) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn laenge(a: P) -> f64 {
    skalar(a, a).sqrt()
}

/// Union-Find
struct Mengen(Vec<usize>);
impl Mengen {
    fn neu(n: usize) -> Self {
        Self((0..n).collect())
    }
    fn wurzel(&mut self, mut i: usize) -> usize {
        while self.0[i] != i {
            self.0[i] = self.0[self.0[i]];
            i = self.0[i];
        }
        i
    }
    fn vereine(&mut self, a: usize, b: usize) {
        let (a, b) = (self.wurzel(a), self.wurzel(b));
        self.0[a] = b;
    }
}

/// Liest binäre und textbasierte STL-Dateien.
pub fn lies_stl(daten: &[u8]) -> Ergebnis<Mesh> {
    let fehler = |m: &str| Fehler::neu("stl_ungueltig", m);
    if daten.is_empty() {
        return Err(fehler("Die STL-Datei ist leer."));
    }
    let mut ecken: Vec<[f32; 3]> = Vec::new();
    let anzahl = daten
        .get(80..84)
        .map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize);
    if anzahl.is_some_and(|n| n.checked_mul(50).is_some_and(|b| daten.len() == 84 + b)) {
        for d in daten[84..].as_chunks::<50>().0 {
            for e in 0..3 {
                let f = |k: usize| {
                    let o = 12 + e * 12 + k * 4;
                    f32::from_le_bytes(d[o..o + 4].try_into().unwrap())
                };
                ecken.push([f(0), f(1), f(2)]);
            }
        }
    } else {
        let text =
            std::str::from_utf8(daten).map_err(|_| fehler("Die STL-Datei ist beschädigt."))?;
        let vollstaendig = text.trim_start().starts_with("solid")
            && text
                .trim_end()
                .lines()
                .last()
                .is_some_and(|z| z.trim().starts_with("endsolid"));
        if !vollstaendig {
            return Err(fehler("Die STL-Datei ist unvollständig."));
        }
        for zeile in text.lines() {
            if let Some(r) = zeile.trim().strip_prefix("vertex") {
                let z: Vec<f32> = r
                    .split_whitespace()
                    .map(|s| s.parse().unwrap_or(f32::NAN))
                    .collect();
                let e: [f32; 3] = z
                    .try_into()
                    .map_err(|_| fehler("Die STL-Datei enthält ungültige Punkte."))?;
                ecken.push(e);
            }
        }
    }
    if ecken.is_empty() || !ecken.len().is_multiple_of(3) {
        return Err(fehler(
            "Die STL-Datei enthält keine vollständigen Dreiecke.",
        ));
    }
    if ecken.iter().flatten().any(|z| !z.is_finite()) {
        return Err(fehler(
            "Die Geometrie enthält ungültige Zahlen (NaN oder unendlich).",
        ));
    }
    let mut index: HashMap<[u32; 3], usize> = HashMap::new();
    let mut punkte = Vec::new();
    let ids: Vec<usize> = ecken
        .iter()
        .map(|e| {
            let e = e.map(|z| z + 0.0); // -0.0 und 0.0 zusammenführen
            *index.entry(e.map(f32::to_bits)).or_insert_with(|| {
                punkte.push(e.map(f64::from));
                punkte.len() - 1
            })
        })
        .collect();
    let alle = ids.len() / 3;
    let dreiecke: Vec<[usize; 3]> = ids
        .as_chunks::<3>()
        .0
        .iter()
        .map(|c| [c[0], c[1], c[2]])
        .filter(|t| t[0] != t[1] && t[1] != t[2] && t[0] != t[2])
        .collect();
    if dreiecke.is_empty() {
        return Err(fehler("Die STL-Datei enthält nur entartete Dreiecke."));
    }
    Ok(Mesh {
        entartet: alle - dreiecke.len(),
        punkte,
        dreiecke,
    })
}

impl Mesh {
    fn ecken(&self, t: &[usize; 3]) -> [P; 3] {
        t.map(|i| self.punkte[i])
    }

    /// Nicht normierte Normale; ihre Länge ist die doppelte Dreiecksfläche.
    fn normale(&self, t: &[usize; 3]) -> P {
        let [a, b, c] = self.ecken(t);
        kreuz(sub(b, a), sub(c, a))
    }

    pub fn analysiere(&self) -> MeshInfo {
        let (mut min, mut max) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
        for p in self.dreiecke.iter().flatten().map(|i| self.punkte[*i]) {
            for k in 0..3 {
                min[k] = min[k].min(p[k]);
                max[k] = max[k].max(p[k]);
            }
        }
        // Je ungerichteter Kante: Anzahl in beiden Richtungen
        let mut kanten: HashMap<(usize, usize), (usize, usize)> = HashMap::new();
        let mut teile = Mengen::neu(self.punkte.len());
        for t in &self.dreiecke {
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                let e = kanten.entry((a.min(b), a.max(b))).or_default();
                if a < b {
                    e.0 += 1
                } else {
                    e.1 += 1
                }
                teile.vereine(a, b);
            }
        }
        let offen = kanten.values().filter(|(a, b)| a + b == 1).count();
        let mehrfach = kanten.values().filter(|(a, b)| a + b > 2).count();
        let verdreht = kanten
            .values()
            .filter(|(a, b)| a + b == 2 && a != b)
            .count();
        let schlechte_punkte = self.nicht_manifold_punkte();

        let mut je_teil: HashMap<usize, f64> = HashMap::new();
        let mut flaeche = 0.0;
        for t in &self.dreiecke {
            let [a, b, c] = self.ecken(t);
            *je_teil.entry(teile.wurzel(t[0])).or_default() += skalar(a, kreuz(b, c)) / 6.0;
            flaeche += laenge(self.normale(t)) / 2.0;
        }
        let geschlossen = offen == 0;
        let manifold = geschlossen && mehrfach == 0 && verdreht == 0 && schlechte_punkte == 0;
        let benutzt: HashSet<usize> = self.dreiecke.iter().flatten().copied().collect();
        let euler = benutzt.len() as i64 - kanten.len() as i64 + self.dreiecke.len() as i64;
        MeshInfo {
            dreiecke: self.dreiecke.len(),
            punkte: benutzt.len(),
            masse: sub(max, min),
            volumen_mm3: je_teil.values().sum(),
            oberflaeche_mm2: flaeche,
            geschlossen,
            manifold,
            offene_kanten: offen,
            mehrfach_kanten: mehrfach,
            falsch_orientierte_kanten: verdreht,
            nicht_manifold_punkte: schlechte_punkte,
            entartete_dreiecke: self.entartet,
            koerper: je_teil.values().filter(|v| **v > 0.0).count(),
            hohlraeume: je_teil.values().filter(|v| **v < 0.0).count(),
            durchbrueche: manifold.then(|| je_teil.len() as i64 - euler / 2),
        }
    }

    /// Punkte, an denen sich mehrere Flächenfächer nur in einer Spitze berühren.
    fn nicht_manifold_punkte(&self) -> usize {
        let mut um: Vec<Vec<(usize, usize)>> = vec![vec![]; self.punkte.len()];
        for t in &self.dreiecke {
            for k in 0..3 {
                um[t[k]].push((t[(k + 1) % 3], t[(k + 2) % 3]));
            }
        }
        um.iter()
            .filter(|f| {
                if f.is_empty() {
                    return false;
                }
                let mut m = Mengen::neu(f.len());
                let mut an: HashMap<usize, usize> = HashMap::new();
                for (i, (a, b)) in f.iter().enumerate() {
                    for n in [a, b] {
                        match an.get(n) {
                            Some(&j) => m.vereine(i, j),
                            None => {
                                an.insert(*n, i);
                            }
                        }
                    }
                }
                let w = m.wurzel(0);
                (1..f.len()).any(|i| m.wurzel(i) != w)
            })
            .count()
    }

    /// Wandstärken, Überhänge und Auflage in der ausgegebenen Lage (Z nach oben).
    pub fn druck_info(&self) -> DruckInfo {
        let zmin = self
            .dreiecke
            .iter()
            .flatten()
            .map(|i| self.punkte[*i][2])
            .fold(f64::INFINITY, f64::min);
        let normalen: Vec<P> = self.dreiecke.iter().map(|t| self.normale(t)).collect();
        let flaechen: Vec<f64> = normalen.iter().map(|n| laenge(*n) / 2.0).collect();

        let mut auflage = 0.0;
        let mut haengt = vec![false; self.dreiecke.len()];
        for (i, t) in self.dreiecke.iter().enumerate() {
            if flaechen[i] < 1e-9 {
                continue;
            }
            let nz = normalen[i][2] / (2.0 * flaechen[i]);
            let boden = self.ecken(t).iter().all(|p| p[2] < zmin + 0.05);
            if boden && nz < -0.99 {
                auflage += flaechen[i];
            } else if !boden && nz < -0.72 {
                haengt[i] = true;
            }
        }
        let mut m = Mengen::neu(self.dreiecke.len());
        let mut an: HashMap<(usize, usize), usize> = HashMap::new();
        for (i, t) in self.dreiecke.iter().enumerate().filter(|(i, _)| haengt[*i]) {
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                if let Some(j) = an.insert((a.min(b), a.max(b)), i) {
                    m.vereine(i, j);
                }
            }
        }
        let mut je: HashMap<usize, f64> = HashMap::new();
        for i in (0..self.dreiecke.len()).filter(|i| haengt[*i]) {
            *je.entry(m.wurzel(i)).or_default() += flaechen[i];
        }

        let (werte, n) = self.wandstaerken(&normalen, &flaechen);
        DruckInfo {
            min_wand_mm: werte.get(werte.len() / 100).copied(),
            anteil_duenn: werte.iter().filter(|w| **w < 1.2).count() as f64 / n.max(1) as f64,
            stichproben: n,
            groesster_ueberhang_mm2: je.values().copied().fold(0.0, f64::max),
            auflageflaeche_mm2: auflage,
        }
    }

    /// Schießt von flächengewichteten Stichproben Strahlen ins Material.
    /// Gezählt werden nur Treffer auf annähernd gegenüberliegende Flächen.
    fn wandstaerken(&self, normalen: &[P], flaechen: &[f64]) -> (Vec<f64>, usize) {
        let gesamt: f64 = flaechen.iter().sum();
        let n = (60_000_000 / self.dreiecke.len().max(1)).clamp(150, 3000);
        let mut werte = Vec::new();
        let (mut tri, mut summe) = (0, flaechen[0]);
        for s in 0..n {
            let ziel = gesamt * (s as f64 + 0.5) / n as f64;
            while summe < ziel && tri + 1 < flaechen.len() {
                tri += 1;
                summe += flaechen[tri];
            }
            let l = 2.0 * flaechen[tri];
            if l < 1e-9 {
                continue;
            }
            let [a, b, c] = self.ecken(&self.dreiecke[tri]);
            // Quasi-zufälliger Punkt im Dreieck, reproduzierbar
            let (mut u, mut v) = (
                (s as f64 * 0.754_877_666).fract(),
                (s as f64 * 0.569_840_291).fract(),
            );
            if u + v > 1.0 {
                (u, v) = (1.0 - u, 1.0 - v);
            }
            let (ab, ac) = (sub(b, a), sub(c, a));
            let p: P = std::array::from_fn(|k| a[k] + u * ab[k] + v * ac[k]);
            let richtung: P = normalen[tri].map(|z| -z / l);
            let naechster = (0..self.dreiecke.len())
                .filter(|i| *i != tri)
                .filter_map(|i| {
                    self.strahl(p, richtung, &self.dreiecke[i])
                        .filter(|d| *d > 1e-4)
                        .map(|d| (d, i))
                })
                .min_by(|x, y| x.0.total_cmp(&y.0));
            if let Some((d, i)) = naechster {
                if skalar(normalen[i], richtung) > 0.5 * 2.0 * flaechen[i] {
                    werte.push(d);
                }
            }
        }
        werte.sort_by(f64::total_cmp);
        (werte, n)
    }

    /// Schnitt Strahl/Dreieck nach Möller-Trumbore
    fn strahl(&self, o: P, r: P, t: &[usize; 3]) -> Option<f64> {
        let [a, b, c] = self.ecken(t);
        let (e1, e2) = (sub(b, a), sub(c, a));
        let h = kreuz(r, e2);
        let det = skalar(e1, h);
        if det.abs() < 1e-12 {
            return None;
        }
        let s = sub(o, a);
        let u = skalar(s, h) / det;
        if !(0.0..=1.0).contains(&u) {
            return None;
        }
        let q = kreuz(s, e1);
        let v = skalar(r, q) / det;
        if v < 0.0 || u + v > 1.0 {
            return None;
        }
        Some(skalar(e2, q) / det)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quader(o: P, g: P) -> Vec<[P; 3]> {
        let e = |i: usize| -> P {
            std::array::from_fn(|k| o[k] + if (i >> k) & 1 == 1 { g[k] } else { 0.0 })
        };
        [
            [0, 2, 1],
            [1, 2, 3],
            [4, 5, 6],
            [5, 7, 6],
            [0, 1, 4],
            [1, 5, 4],
            [2, 6, 3],
            [3, 6, 7],
            [0, 4, 2],
            [2, 4, 6],
            [1, 3, 5],
            [3, 7, 5],
        ]
        .iter()
        .map(|t| t.map(e))
        .collect()
    }

    fn mesh(dreiecke: &[[P; 3]]) -> Mesh {
        lies_stl(&stl(dreiecke)).unwrap()
    }

    fn stl(dreiecke: &[[P; 3]]) -> Vec<u8> {
        let mut d = vec![0u8; 80];
        d.extend((dreiecke.len() as u32).to_le_bytes());
        for t in dreiecke {
            d.extend([0u8; 12]);
            for z in t.iter().flatten() {
                d.extend((*z as f32).to_le_bytes());
            }
            d.extend([0u8; 2]);
        }
        d
    }

    #[test]
    fn wuerfel_ist_in_ordnung() {
        let i = mesh(&quader([0.0; 3], [10.0, 20.0, 30.0])).analysiere();
        assert!(i.geschlossen && i.manifold);
        assert_eq!(
            (i.punkte, i.koerper, i.hohlraeume, i.durchbrueche),
            (8, 1, 0, Some(0))
        );
        assert!((i.volumen_mm3 - 6000.0).abs() < 1e-6);
        assert!((i.oberflaeche_mm2 - 2200.0).abs() < 1e-6);
        assert_eq!(i.masse, [10.0, 20.0, 30.0]);
    }

    #[test]
    fn erkennt_loch_verdrehung_und_teile() {
        let mut q = quader([0.0; 3], [10.0; 3]);
        q.pop();
        let i = mesh(&q).analysiere();
        assert!(!i.geschlossen && !i.manifold);
        assert_eq!(i.offene_kanten, 3);

        let mut q = quader([0.0; 3], [10.0; 3]);
        q[0].swap(0, 1);
        let i = mesh(&q).analysiere();
        assert!(i.geschlossen && !i.manifold);
        assert_eq!(i.falsch_orientierte_kanten, 3);

        let mut q = quader([0.0; 3], [10.0; 3]);
        q.extend(quader([20.0, 0.0, 0.0], [5.0; 3]));
        assert_eq!(mesh(&q).analysiere().koerper, 2);
    }

    #[test]
    fn erkennt_beruehrung_an_kante_und_ecke() {
        let mut kante = quader([0.0; 3], [10.0; 3]);
        kante.extend(quader([10.0, 10.0, 0.0], [10.0; 3]));
        let i = mesh(&kante).analysiere();
        assert!(!i.manifold);

        let mut ecke = quader([0.0; 3], [10.0; 3]);
        ecke.extend(quader([10.0; 3], [10.0; 3]));
        let i = mesh(&ecke).analysiere();
        assert!(!i.manifold);
        assert_eq!(i.nicht_manifold_punkte, 1);
    }

    #[test]
    fn misst_wand_ueberhang_und_auflage() {
        let d = mesh(&quader([0.0; 3], [50.0, 50.0, 0.8])).druck_info();
        assert!((d.min_wand_mm.unwrap() - 0.8).abs() < 1e-3 && d.anteil_duenn > 0.9);
        assert!((d.auflageflaeche_mm2 - 2500.0).abs() < 1.0);
        assert_eq!(d.groesster_ueberhang_mm2, 0.0);
        // Platte schwebt über einem schmalen Fuß
        let mut t = quader([20.0, 20.0, 0.0], [5.0; 3]);
        t.extend(quader([0.0, 0.0, 6.0], [50.0, 50.0, 5.0]));
        assert!((mesh(&t).druck_info().groesster_ueberhang_mm2 - 2500.0).abs() < 1.0);
    }

    #[test]
    fn weist_kaputte_dateien_ab() {
        assert!(lies_stl(b"").is_err());
        assert!(lies_stl(b"solid x\nendsolid x").is_err());
        assert!(lies_stl(
            b"solid x\nfacet normal 0 0 1\nvertex 0 0 0\nvertex 1 0 0\nvertex 0 1 0\n"
        )
        .is_err());
        assert!(lies_stl(&[0xFF; 200]).is_err());
        let mut q = quader([0.0; 3], [10.0; 3]);
        q[0][0][0] = f64::NAN;
        assert!(lies_stl(&stl(&q)).is_err());
    }
}
