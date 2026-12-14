// L-Winkel - erstellt mit Halterwerk. Alle Maße in mm.
// BOSL2 muss hier stehen: Neue OpenSCAD-Versionen geben $-Variablen nicht durch „use“ weiter.
include <BOSL2/std.scad>
use <halterwerk/l_winkel.scad>

/* [Form] */
// Länge des ersten Schenkels in mm
schenkel_a = 50; // [15:0.5:250]
// Länge des zweiten Schenkels in mm
schenkel_b = 50; // [15:0.5:250]
// Breite des Winkels (Druckhöhe) in mm
breite = 30; // [12:0.5:200]
// Wandstärke in mm
wandstaerke = 5; // [2:0.1:15]
// Verstärkung in der Innenecke in mm
verstaerkung = 6; // [0:0.5:40]
// Geschlossene Seitenwange als Versteifung
seitenwange = false;

/* [Schrauben] */
// Schraubendurchmesser in mm
schraube_d = 4; // [2.5:0.5:8]
// Schrauben in Schenkel A
loecher_a = 2; // [0:1:6]
// Schrauben in Schenkel B
loecher_b = 2; // [0:1:6]
// Länge der Langlöcher in mm (0 = runde Löcher)
langloch = 0; // [0:0.5:30]
// Senkung für Senkkopfschrauben
senkung = true;

l_winkel(
    schenkel_a = schenkel_a,
    schenkel_b = schenkel_b,
    breite = breite,
    wandstaerke = wandstaerke,
    verstaerkung = verstaerkung,
    seitenwange = seitenwange,
    schraube_d = schraube_d,
    loecher_a = loecher_a,
    loecher_b = loecher_b,
    langloch = langloch,
    senkung = senkung
);
