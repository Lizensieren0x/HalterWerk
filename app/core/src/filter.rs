//! Verhindert, dass fremder (KI-erzeugter) SCAD-Code beliebige lokale Dateien einliest.
//! OpenSCAD kann weder Programme starten noch Dateien schreiben; Lesezugriffe sind der
//! einzige Weg nach draußen und werden hier auf die mitgelieferten Bibliotheken begrenzt.

use crate::{Ergebnis, Fehler};

const ERLAUBTE_BIBLIOTHEKEN: [&str; 2] = ["BOSL2/", "halterwerk/"];
const VERBOTEN: [&str; 8] = [
    "import",
    "surface",
    "import_stl",
    "import_dxf",
    "import_off",
    "dxf_dim",
    "dxf_cross",
    "dxf_linear_extrude",
];
const MAX_LAENGE: usize = 200_000;

pub fn pruefe(code: &str) -> Ergebnis<()> {
    let fehler = |m: String| Err(Fehler::neu("code_unzulaessig", m));
    if code.trim().is_empty() {
        return fehler("Der OpenSCAD-Code ist leer.".into());
    }
    if code.len() > MAX_LAENGE {
        return fehler("Der OpenSCAD-Code ist zu lang.".into());
    }
    let z: Vec<char> = code.chars().collect();
    // Leerraum und Kommentare überspringen
    let weiter = |mut i: usize| loop {
        if z.get(i).is_some_and(|c| c.is_whitespace()) {
            i += 1;
        } else if z.get(i) == Some(&'/') && z.get(i + 1) == Some(&'/') {
            while i < z.len() && z[i] != '\n' {
                i += 1;
            }
        } else if z.get(i) == Some(&'/') && z.get(i + 1) == Some(&'*') {
            i += 2;
            while i < z.len() && !(z[i] == '*' && z.get(i + 1) == Some(&'/')) {
                i += 1;
            }
            i += 2;
        } else {
            return i;
        }
    };
    let mut i = weiter(0);
    while i < z.len() {
        let c = z[i];
        if c == '"' {
            i += 1;
            while i < z.len() && z[i] != '"' {
                i += if z[i] == '\\' { 2 } else { 1 };
            }
            i += 1;
        } else if c.is_ascii_alphanumeric() || c == '_' || c == '$' {
            let start = i;
            while i < z.len() && (z[i].is_ascii_alphanumeric() || z[i] == '_' || z[i] == '$') {
                i += 1;
            }
            let wort: String = z[start..i].iter().collect();
            let j = weiter(i);
            if VERBOTEN.contains(&wort.as_str()) {
                return fehler(format!(
                    "„{wort}“ ist nicht erlaubt, weil damit lokale Dateien gelesen werden."
                ));
            }
            if wort == "file" && z.get(j) == Some(&'=') {
                return fehler("Der Parameter „file“ ist nicht erlaubt.".into());
            }
            if (wort == "include" || wort == "use") && z.get(j) == Some(&'<') {
                let pfad: String = z[j + 1..].iter().take_while(|c| **c != '>').collect();
                let erlaubt = ERLAUBTE_BIBLIOTHEKEN.iter().any(|b| pfad.starts_with(b))
                    && !pfad.contains("..")
                    && !pfad.contains('\\');
                if !erlaubt {
                    return fehler(format!("Die Bibliothek „{pfad}“ ist nicht erlaubt. Verfügbar sind BOSL2 und halterwerk."));
                }
                i = j + pfad.chars().count() + 2;
            }
        } else {
            i += 1;
        }
        i = weiter(i);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::pruefe;

    #[test]
    fn erlaubt_normalen_code() {
        for c in [
            "include <BOSL2/std.scad>\nuse <halterwerk/klemme.scad>\ncube(1);",
            "// import(\"x\")\n/* surface */ echo(\"import\"); cube(1);",
            "importance = 3; cube(importance);",
        ] {
            pruefe(c).unwrap();
        }
    }

    #[test]
    fn verbietet_dateizugriff() {
        for c in [
            "import(\"C:/geheim.stl\");",
            "surface (file=\"/etc/passwd\");",
            "include </etc/passwd>",
            "include <BOSL2/../../geheim.scad>",
            "use<C:/x.scad>",
            "include /* x */ <C:/x.scad>",
            "linear_extrude(height=1, file = \"x.dxf\");",
            "/* */ import /* */ (\"a\");",
            "",
        ] {
            assert!(pruefe(c).is_err(), "{c}");
        }
    }
}
